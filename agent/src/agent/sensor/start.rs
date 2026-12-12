use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use flowlang::datastore::DataStore;
use flowlang::command::Command;
use flowlang::flowlang::system::time::time;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &[], || {
        start()
    })
}

pub fn start() -> DataObject {
// start (docs/perception-contract.md section 5): the journal tailer, the
// contract's reference implementation - purely procedural end to end.
// Explicit and killable like the executive. Every sweep stats each
// control's patch journal (mtime gate - journals are read only when they
// actually moved; storage is dev.code.patch_journal's, instance-local), turns each new entry into one store_change envelope,
// binds the claims whose source pointers name the changed facet (stale by
// hash compare), and hands it to agent-executive-perceive. Because acts
// go through platform commands, the executive's own writes return here:
// the self-model, for free.
// Sensor runtime state under one globals key (the executive's pattern).
// The cursor persists at runtime/agent/store_sense.json (the git
// sensor's persisted-state pattern): a restart resumes from it, so
// entries journaled while the sensor was down are perceived instead of
// dropped. A box with no persisted state starts at `now` - a fresh
// start never replays history.
fn ensure_sensor_state(g: &mut DataObject) -> DataObject {
    if !g.has("AGENT_SENSOR_STORE") {
        let mut st = DataObject::new();
        st.put_boolean("running", false);
        st.put_int("cursor", 0);
        st.put_int("emitted_total", 0);
        st.put_int("started", 0);
        st.put_string("last_label", "");
        st.put_int("last_bound", 0);
        g.put_object("AGENT_SENSOR_STORE", st);
    }
    g.get_object("AGENT_SENSOR_STORE")
}

// Patches newer than `since`, oldest first, through dev.code.patch_journal
// (which answers from the instance-local runtime journal, or the legacy
// record when a control has none). read is newest-first, so the window
// grows until it reaches back past `since`.
fn patches_since(lib: &str, ctlid: &str, since: i64) -> Vec<DataObject> {
    let mut limit: i64 = if since <= 0 { 0 } else { 32 };
    loop {
        let mut a = DataObject::new();
        a.put_string("op", "read");
        a.put_string("lib", lib);
        a.put_string("ctl", ctlid);
        a.put_string("to_lib", "");
        a.put_object("entry", DataObject::new());
        a.put_int("limit", limit);
        a.put_boolean("dry_run", false);
        a.put_string("nn_sessionid", "");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            flowlang::command::Command::lookup("dev", "code", "patch_journal").execute(a)
        }));
        let r = match r { Ok(Ok(r)) => if r.has("a") { r.get_object("a") } else { r }, _ => return Vec::new() };
        let list = match r.try_get_array("patches") { Ok(l) => l, Err(_) => return Vec::new() };
        let total = r.try_get_int("total").unwrap_or(0);
        let mut out: Vec<DataObject> = Vec::new();
        let mut reached = false;
        for i in 0..list.len() {
            if let Ok(e) = list.try_get_object(i) {
                if e.try_get_int("time").unwrap_or(0) > since { out.push(e); } else { reached = true; }
            }
        }
        if reached || limit <= 0 || limit >= total { out.reverse(); return out; }
        limit *= 4;
    }
}
fn content_hash(s: &str) -> String {
    // FNV-1a over the \r-normalized source - MUST stay in sync with
    // remember/recall/read_control_facet/patch_control_facet.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}
// Claims whose source pointers name the changed lib.ctl facet, stale by
// comparing the stamped hash to the referent's current content hash.
fn bind_claims(store: &DataStore, chg_lib: &str, chg_ctl: &str, chg_facet: &str) -> DataArray {
    let mut out = DataArray::new();
    let mut libs: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&store.root) {
        for e in rd.flatten() {
            if e.path().is_dir() {
                if let Ok(n) = e.file_name().into_string() { libs.push(n); }
            }
        }
    }
    libs.sort();
    for lib in libs {
        if !store.exists(&lib, "controls") { continue; }
        let list = store.get_data(&lib, "controls").get_object("data").get_array("list");
        for i in 0..list.len() {
            let item = list.get_object(i);
            if !item.has("name") || !item.has("id") { continue; }
            let id = item.get_string("id");
            if !store.exists(&lib, &id) { continue; }
            let dd = store.get_data(&lib, &id).get_object("data");
            // one-memory-cycle: a domain's effective claims are the union
            // of its facet (legacy array or JSONL) and the instance-local
            // overlay - a later overlay line with the same claim supersedes.
            fn mem_union(src: &str, lib: &str, ctl: &str) -> DataArray {
                let t = src.trim();
                let mut v: Vec<DataObject> = Vec::new();
                if t.starts_with('[') {
                    if let Ok(w) = DataObject::try_from_string(&format!("{{\"a\":{}}}", t)) {
                        if let Ok(a) = w.try_get_array("a") {
                            for i in 0..a.len() { if let Ok(o) = a.try_get_object(i) { v.push(o); } }
                        }
                    }
                } else {
                    for ln in t.lines() {
                        let ln = ln.trim();
                        if ln.starts_with('{') {
                            if let Ok(o) = DataObject::try_from_string(ln) { v.push(o); }
                        }
                    }
                }
                let of = format!("runtime/agent/memory-overlay/{}.{}.jsonl", lib, ctl);
                for ln in std::fs::read_to_string(&of).unwrap_or_default().lines() {
                    let ln = ln.trim();
                    if !ln.starts_with('{') { continue; }
                    if let Ok(o) = DataObject::try_from_string(ln) {
                        if !o.has("claim") { continue; }
                        let c = o.get_string("claim");
                        let mut hit = false;
                        for e in v.iter_mut() {
                            if e.has("claim") && e.get_string("claim").trim() == c.trim() { *e = o.clone(); hit = true; break; }
                        }
                        if !hit { v.push(o); }
                    }
                }
                let mut out = DataArray::new();
                for o in v { out.push_object(o); }
                out
            }
            let msrc = if dd.has("memory") { dd.get_string("memory") } else { String::new() };
            let a = mem_union(&msrc, &lib, &item.get_string("name"));
            if a.len() == 0 { continue; }
            for j in 0..a.len() {
                let e = match a.try_get_object(j) { Ok(e) => e, Err(_) => continue };
                if !e.has("claim") || !e.has("source") { continue; }
                let src = match e.try_get_object("source") { Ok(s) => s, Err(_) => continue };
                if !src.has("lib") || !src.has("ctl") || !src.has("facet") || !src.has("hash") { continue; }
                if src.get_string("lib") != chg_lib || src.get_string("ctl") != chg_ctl { continue; }
                if !chg_facet.is_empty() && src.get_string("facet") != chg_facet { continue; }
                // referent's current content vs the stamped hash
                let mut stale = true;
                let sfacet = src.get_string("facet");
                let mut sid = String::new();
                if store.exists(chg_lib, "controls") {
                    let cl = store.get_data(chg_lib, "controls").get_object("data").get_array("list");
                    for k in 0..cl.len() {
                        let c = cl.get_object(k);
                        if c.has("name") && c.get_string("name") == chg_ctl { sid = c.get_string("id"); break; }
                    }
                }
                if !sid.is_empty() && store.exists(chg_lib, &sid) {
                    let sdata = store.get_data(chg_lib, &sid).get_object("data");
                    if sdata.has(&sfacet) {
                        let content = sdata.get_string(&sfacet).replace("\r", "");
                        stale = content_hash(&content) != src.get_string("hash");
                    }
                }
                let mut c = DataObject::new();
                c.put_string("lib", &lib);
                c.put_string("ctl", &item.get_string("name"));
                c.put_string("claim", &e.get_string("claim"));
                c.put_boolean("stale", stale);
                out.push_object(c);
            }
        }
    }
    out
}

let mut g = DataStore::globals();
let mut st = ensure_sensor_state(&mut g);
if st.get_boolean("running") {
    let mut o = DataObject::new();
    o.put_string("status", "ok");
    o.put_boolean("already_running", true);
    return o;
}
st.put_boolean("running", true);
let mut cursor = time();
if let Ok(s) = std::fs::read_to_string("runtime/agent/store_sense.json") {
    // guard the shape: try_from_string panics on well-formed non-object JSON
    if s.trim_start().starts_with('{') {
        if let Ok(o) = DataObject::try_from_string(&s) {
            if o.has("cursor") {
                let c = o.get_int("cursor");
                if c > 0 { cursor = c; }
            }
        }
    }
}
st.put_int("cursor", cursor);
st.put_int("started", time());

std::thread::spawn(move || {
    let g = DataStore::globals();
    loop {
        let st = g.get_object("AGENT_SENSOR_STORE");
        if !st.get_boolean("running") { break; }
        let mut st = st;
        let cursor = st.get_int("cursor");
        let t0 = time();
        let store = DataStore::new();
        let mut libs: Vec<String> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&store.root) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    if let Ok(n) = e.file_name().into_string() { libs.push(n); }
                }
            }
        }
        libs.sort();
        for lib in libs {
            if !store.exists(&lib, "controls") { continue; }
            let list = store.get_data(&lib, "controls").get_object("data").get_array("list");
            for i in 0..list.len() {
                let item = list.get_object(i);
                if !item.has("name") || !item.has("id") { continue; }
                let name = item.get_string("name");
                let id = item.get_string("id");
                // mtime gate: read a journal only when it moved. Patch
                // history is instance-local (dev.code.patch_journal): the
                // runtime index record is rewritten on every append; a
                // control not yet journaled there still has its legacy
                // <id>_patches record.
                let mut mt: i64 = 0;
                for (jl, jid) in [("runtime".to_string(), format!("dev_journal_{}_{}", lib, id)), (lib.clone(), format!("{}_patches", id))] {
                    if let Ok(m) = std::fs::metadata(store.get_data_file(&jl, &jid)) {
                        if let Ok(t) = m.modified() {
                            if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) { mt = mt.max(d.as_millis() as i64); }
                        }
                    }
                }
                if mt <= cursor { continue; }
                for e in patches_since(&lib, &id, cursor) {
                    let et = if e.has("time") { e.get_int("time") } else { 0 };
                    if et <= cursor || et > t0 { continue; }
                    let facet = if e.has("facet") { e.get_string("facet") } else { String::new() };
                    let mut payload = DataObject::new();
                    payload.put_string("lib", &lib);
                    payload.put_string("ctl", &name);
                    payload.put_string("id", &id);
                    if !facet.is_empty() { payload.put_string("facet", &facet); }
                    let mut patch = DataObject::new();
                    if e.has("patch_id") { patch.put_string("id", &e.get_string("patch_id")); }
                    if e.has("label") { patch.put_string("label", &e.get_string("label")); }
                    if e.has("author") { patch.put_string("author", &e.get_string("author")); }
                    payload.put_object("patch", patch);
                    let claims = bind_claims(&store, &lib, &name, &facet);
                    let mut env = DataObject::new();
                    env.put_int("v", 1);
                    env.put_string("kind", "store_change");
                    env.put_int("time", et);
                    env.put_string("sensor", "store");
                    env.put_object("payload", payload);
                    let nbound = claims.len() as i64;
                    env.put_array("claims", claims);
                    let delivered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let cmd = Command::lookup("agent", "executive", "perceive");
                        let mut args = DataObject::new();
                        args.put_object("perception", env);
                        cmd.execute(args)
                    }));
                    if let Ok(Ok(_)) = delivered {
                        st.put_int("emitted_total", st.get_int("emitted_total") + 1);
                        let label = if e.has("label") { e.get_string("label") } else { format!("{}.{}", lib, name) };
                        st.put_string("last_label", &label);
                        st.put_int("last_bound", nbound);
                    }
                }
            }
        }
        st.put_int("cursor", t0);
        let _ = std::fs::create_dir_all("runtime/agent");
        let _ = std::fs::write("runtime/agent/store_sense.json",
                               format!("{{\"cursor\":{}}}", t0));
        // the system sensor rides the same loop (H4): one sweep every
        // 15 ticks (~30s) - one sensor family, one loop, no second
        // scheduler. The sweep itself coalesces (band crossings only),
        // so this cadence sets latency, not volume.
        let ticks = if st.has("sys_ticks") { st.get_int("sys_ticks") } else { 0 } + 1;
        st.put_int("sys_ticks", ticks);
        if ticks % 15 == 0 {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::agent::sensor::system_sense::system_sense()
            }));
            // the git sensor rides the same cadence (brick 4): one
            // porcelain status per registered repo, emission edge-
            // triggered, so ~30s sets latency, not volume.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::agent::sensor::git_sense::git_sense()
            }));
        }
        std::thread::sleep(std::time::Duration::from_millis(2000));
    }
});

let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_boolean("already_running", false);
o

}
