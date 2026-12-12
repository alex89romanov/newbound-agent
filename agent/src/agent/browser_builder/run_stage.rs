use ndata::dataobject::DataObject;
use flowlang::datastore::DataStore;
use std::process::{Command, Stdio};
use std::fs::File;
use std::path::Path;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["stage"], || {
        let arg_0: String = o.get_string("stage");
        run_stage(arg_0)
    })
}

pub fn run_stage(stage: String) -> DataObject {
// Run one build stage. `patch` and `repatch` run synchronously (text
// edits); every heavy stage is launched detached via setsid, logging to
// workspace/build.log, with its pid recorded in workspace/build.pid.
// `rebuild` is the update path: repatch inline, then the build stage.
// Refuses to start a second stage while one is still running.
fn prop(key: &str, dflt: &str) -> String {
    (|| -> Option<String> {
        let r = DataStore::globals().try_get_object("system").ok()?
            .try_get_object("apps").ok()?.try_get_object("agent").ok()?
            .try_get_object("runtime").ok()?;
        match r.try_get_string(key) { Ok(v) if !v.trim().is_empty() => Some(v.trim().to_string()), _ => None }
    })().unwrap_or_else(|| dflt.to_string())
}
fn err(m: String) -> DataObject { let mut o = DataObject::new(); o.put_string("status","err"); o.put_string("msg", &m); o }

let stage = stage.trim().to_string();
let allowed = ["download","extract","patch","repatch","configure","deps","build","rebuild","package","clean","all"];
if !allowed.contains(&stage.as_str()) {
    return err(format!("unknown stage {:?} (allowed: {})", stage, allowed.join(", ")));
}

let workspace = prop("NOOBSCAPE_WORKSPACE", "/newbound/runtime/agent/noobscape-build");
let version   = prop("NOOBSCAPE_VERSION", "128.0esr");

// patch is our Rust anchored patcher, run inline.
if stage == "patch" {
    let r = crate::agent::browser_builder::apply_patch::apply_patch();
    return r;
}
// repatch restores the pristine source first, so an updated block lands.
if stage == "repatch" {
    return crate::agent::browser_builder::repatch::repatch();
}

// The assets are the kit's source of truth: refresh the workspace copy at
// every launch so an asset fix can never lose to a stale materialization.
let m = crate::agent::browser_builder::materialize_kit::materialize_kit();
if m.get_string("status") != "ok" { return m; }

if !Path::new(&format!("{}/build.sh", workspace)).is_file() {
    return err(format!("build kit not materialized in {} (run materialize_kit first)", workspace));
}

// Refuse to stack: is a previous stage still alive?
let pidfile = format!("{}/build.pid", workspace);
if let Ok(s) = std::fs::read_to_string(&pidfile) {
    if let Ok(pid) = s.trim().parse::<i64>() {
        // A finished stage can linger as a zombie (/proc entry still
        // present), so liveness must exclude state Z.
        let alive = pid > 0 && std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()
            .and_then(|st| st.rsplit(')').next().map(|r| r.trim_start().chars().next() != Some('Z')))
            .unwrap_or(false);
        if alive {
            return err(format!("a build stage is already running (pid {}); wait for it or stop it first", pid));
        }
    }
}

// rebuild: repatch inline (fails loud before anything is launched), then
// launch the ordinary build stage - incremental, so minutes not hours.
let mut repatch_msg = String::new();
let launch = if stage == "rebuild" {
    let r = crate::agent::browser_builder::repatch::repatch();
    if r.get_string("status") != "ok" { return r; }
    repatch_msg = if r.has("msg") { r.get_string("msg") } else { "repatched".to_string() };
    "build".to_string()
} else { stage.clone() };

let logpath = format!("{}/build.log", workspace);
let log = match File::create(&logpath) { Ok(f) => f, Err(e) => return err(format!("cannot open log {}: {}", logpath, e)) };
let logerr = match log.try_clone() { Ok(f) => f, Err(e) => return err(format!("log clone: {}", e)) };

// setsid detaches into a new session so the build survives this call
// returning (and even a newbound restart). stdbuf keeps the log live.
// 'all' must carry the Noobscape mechanism, which lives in the Rust
// apply_patch command — build.sh's own patch stage only applies patches/.
// Chain it between deps and build via `newbound exec`, and gate the build
// on the mechanism marker actually being present in the source.
let script = if launch == "all" {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "newbound".to_string());
    let root = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|_| ".".to_string());
    let cpp = format!("{}/work/firefox-{}/docshell/base/nsDocShell.cpp", workspace, version);
    format!(
        "cd '{ws}' && FIREFOX_VERSION='{v}' WORKDIR='{ws}/work' stdbuf -oL -eL ./build.sh download extract patch deps && (cd '{root}' && '{exe}' exec agent browser_builder apply_patch '{{}}') && grep -q NoobscapeStartWatcher '{cpp}' && cd '{ws}' && FIREFOX_VERSION='{v}' WORKDIR='{ws}/work' stdbuf -oL -eL ./build.sh build; echo \"===NOOBSCAPE_STAGE_EXIT $?===\"",
        ws = workspace, v = version, root = root, exe = exe, cpp = cpp
    )
} else {
    format!(
        "cd '{ws}' && FIREFOX_VERSION='{v}' WORKDIR='{ws}/work' stdbuf -oL -eL ./build.sh {stage}; echo \"===NOOBSCAPE_STAGE_EXIT $?===\"",
        ws = workspace, v = version, stage = launch
    )
};
// The newbound server runs with an EMPTY environment (no PATH at all), and we
// don't env_clear here — so the child inherits that empty env and the bare
// `stdbuf` in the script line fails with "command not found" before build.sh's
// own PATH bootstrap can run. Guarantee a minimal tool PATH (Nix coreutils,
// which carries stdbuf, plus the conventional dirs) for the spawn. build.sh
// re-prepends these itself too; this only seeds the outer `bash -c` resolution.
let mut seed_path = String::new();
for e in std::fs::read_dir("/nix/store").into_iter().flatten().flatten() {
    let name = e.file_name().to_string_lossy().to_string();
    if name.contains("coreutils") {
        let bin = format!("{}/bin", e.path().display());
        if Path::new(&bin).is_dir() { seed_path = format!("{}:{}", bin, seed_path); }
    }
}
let tool_path = format!("{}/usr/bin:/bin:/usr/local/bin:/run/current-system/sw/bin", seed_path);
let child = Command::new("setsid").arg("bash").arg("-c").arg(&script)
    .env("PATH", &tool_path)
    .stdin(Stdio::null()).stdout(Stdio::from(log)).stderr(Stdio::from(logerr))
    .spawn();
let mut child = match child { Ok(c) => c, Err(e) => return err(format!("spawn failed: {}", e)) };
let pid = child.id();
// Reap the child when it exits — without this it stays a zombie whose
// /proc entry makes every liveness check read the stage as running.
std::thread::spawn(move || { let _ = child.wait(); });

let _ = std::fs::write(&pidfile, pid.to_string());
let _ = std::fs::write(format!("{}/build.stage", workspace), &launch);

let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_string("stage", &launch);
o.put_int("pid", pid as i64);
o.put_string("log", &logpath);
let msg = if repatch_msg.is_empty() {
    format!("stage '{}' started (pid {})", launch, pid)
} else {
    format!("{}; build started (pid {})", repatch_msg, pid)
};
o.put_string("msg", &msg);
o
}
