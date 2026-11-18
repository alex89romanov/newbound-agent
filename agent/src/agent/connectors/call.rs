use ndata::dataobject::DataObject;
use ndata::data::Data;
use ndata::dataarray::DataArray;
use flowlang::datastore::DataStore;
use std::io::Read;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::Path;
use crate::agent::connectors::tools::*;

// The door (docs/connectors.md §2.4): every tool call of a connector build
// runs here, with the library pinned to the build's conn_<service>.

/// Run a platform command; the reply unwrapped, a panic as {status: err}.
pub fn run_cmd(lib: &str, ctl: &str, cmd: &str, args: DataObject) -> DataObject {
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        flowlang::command::Command::lookup(lib, ctl, cmd).execute(args)
    }));
    match out {
        Ok(Ok(r)) => if r.has("a") {
            match r.get_property("a") { Data::DObject(_) => r.get_object("a"), other => { let mut o = DataObject::new(); o.put_string("status", "ok"); o.set_property("msg", other); o } }
        } else { r },
        Ok(Err(e)) => reply_err(&format!("{}.{}.{} failed: {:?}", lib, ctl, cmd, e)),
        Err(_) => reply_err(&format!("{}.{}.{} isn't available on this instance.", lib, ctl, cmd)),
    }
}

fn ok_of(r: &DataObject) -> bool { r.try_get_string("status").unwrap_or_default() == "ok" }
fn msg_of(r: &DataObject) -> String { r.try_get_string("msg").unwrap_or_else(|_| r.to_string()) }

/// A setting from runtime/agent/botd.properties (live globals).
pub fn agent_setting(key: &str, default: &str) -> String {
    let v = (|| -> Option<String> {
        let g = DataStore::globals();
        let rt = g.try_get_object("system").ok()?.try_get_object("apps").ok()?
            .try_get_object("agent").ok()?.try_get_object("runtime").ok()?;
        rt.try_get_string(key).ok()
    })();
    match v { Some(s) if !s.trim().is_empty() => s.trim().to_string(), _ => default.to_string() }
}

// ---------------------------------------------------------------- links

#[cfg(unix)]
fn link_dir(src: &Path, dst: &Path) -> std::io::Result<()> { std::os::unix::fs::symlink(src, dst) }
// Windows: a directory symlink needs Developer Mode or elevation, so fall
// back to a junction, as dev.github.import does.
#[cfg(windows)]
fn link_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    let s = src.to_string_lossy().to_string();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    if std::os::windows::fs::symlink_dir(&s, dst).is_ok() { return Ok(()); }
    let out = std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J")
        .arg(dst).arg(&s).stdin(std::process::Stdio::null()).output()?;
    if out.status.success() { Ok(()) }
    else { Err(std::io::Error::new(std::io::ErrorKind::Other, String::from_utf8_lossy(&out.stderr).trim().to_string())) }
}

// ---------------------------------------------------------------- fetch

pub fn is_private_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified() || v.is_broadcast()
                || v.is_multicast() || o[0] == 0 || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) || o[0] >= 240
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() { return is_private_ip(&IpAddr::V4(m)); }
            let s = v.segments();
            v.is_loopback() || v.is_unspecified() || v.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80
        }
    }
}

/// (scheme, host, port) of an http(s) URL.
fn split_url(u: &str) -> Option<(String, String, u16)> {
    let lower = u.trim().to_ascii_lowercase();
    let (scheme, rest) = if lower.starts_with("https://") { ("https", &u.trim()[8..]) }
        else if lower.starts_with("http://") { ("http", &u.trim()[7..]) } else { return None };
    let authority: String = rest.chars().take_while(|c| *c != '/' && *c != '?' && *c != '#').collect();
    if authority.contains('@') || authority.is_empty() { return None; }
    let default = if scheme == "https" { 443 } else { 80 };
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')?;
        let h = authority[1..end].to_string();
        let p = authority[end + 1..].trim_start_matches(':');
        (h, if p.is_empty() { default } else { p.parse().ok()? })
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse().ok()?),
            None => (authority.clone(), default),
        }
    };
    Some((scheme.to_string(), host.to_ascii_lowercase(), port))
}

fn join_location(base: &str, loc: &str) -> String {
    let loc = loc.trim();
    let l = loc.to_ascii_lowercase();
    if l.starts_with("http://") || l.starts_with("https://") { return loc.to_string(); }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if loc.starts_with("//") { return format!("{}:{}", scheme, loc); }
    let authority: String = rest.chars().take_while(|c| *c != '/' && *c != '?' && *c != '#').collect();
    if loc.starts_with('/') { return format!("{}://{}{}", scheme, authority, loc); }
    let path: String = rest[authority.len()..].chars().take_while(|c| *c != '?' && *c != '#').collect();
    let dir = match path.rfind('/') { Some(i) => &path[..=i], None => "/" };
    format!("{}://{}{}{}", scheme, authority, dir, loc)
}

fn textual(ctype: &str) -> bool {
    let c = ctype.to_ascii_lowercase();
    c.starts_with("text/") || c.contains("json") || c.contains("xml") || c.contains("yaml") || c.contains("markdown")
}

/// GET one text page: http(s) only; a private or local address only when its
/// host is in `allowed` (typed by the person); every redirect hop checked the
/// same way; DNS answers pinned so the checked address is the one used; at
/// most DOC_MAX_BYTES and DOC_TIMEOUT_SECS. Returns (final url, type, text).
pub fn fetch_text(url: &str, allowed: &[String]) -> Result<(String, String, String), String> {
    let mut current = url.trim().to_string();
    for hop in 0..=DOC_MAX_REDIRECTS {
        let (_scheme, host, port) = split_url(&current)
            .ok_or_else(|| format!("\"{}\" isn't an http(s) address I can read (no user names or passwords in it).", clamp_text(&current, 120)))?;
        let typed = allowed.iter().any(|h| *h == host);
        let addrs: Vec<SocketAddr> = (host.as_str(), port).to_socket_addrs()
            .map_err(|_| format!("Couldn't find the address of {}.", host))?.collect();
        if addrs.is_empty() { return Err(format!("Couldn't find the address of {}.", host)); }
        if !typed && addrs.iter().any(|a| is_private_ip(&a.ip())) {
            return Err(if hop == 0 {
                format!("{} is a private or local address, and the person didn't type it in the form, so it can't be read.", host)
            } else {
                format!("The page redirected to {}, a private or local address the person didn't type, so the redirect wasn't followed.", host)
            });
        }
        let pinned = addrs.clone();
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(DOC_TIMEOUT_SECS))
            .redirects(0)
            .user_agent("Newbound-connector-builder/1")
            .resolver(move |_netloc: &str| -> std::io::Result<Vec<SocketAddr>> { Ok(pinned.clone()) })
            .build();
        let resp = match agent.get(&current)
            .set("Accept", "text/html, text/markdown, text/plain, application/json;q=0.9, */*;q=0.1").call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                if (300..400).contains(&code) { r } else { return Err(format!("{} answered HTTP {}.", clamp_text(&current, 120), code)); }
            }
            Err(e) => return Err(format!("Couldn't read {}: {}.", clamp_text(&current, 120), e.kind())),
        };
        let code = resp.status();
        if (300..400).contains(&code) {
            let loc = resp.header("location").map(|s| s.to_string())
                .ok_or_else(|| format!("{} redirected without saying where.", clamp_text(&current, 120)))?;
            current = join_location(&current, &loc);
            continue;
        }
        let ctype = resp.content_type().to_string();
        if !textual(&ctype) {
            return Err(format!("{} is {}, not a text page; only text can be read.", clamp_text(&current, 120), ctype));
        }
        let mut buf = Vec::new();
        resp.into_reader().take(DOC_MAX_BYTES as u64 + 1).read_to_end(&mut buf)
            .map_err(|e| format!("Couldn't read {}: {}.", clamp_text(&current, 120), e))?;
        let cut = buf.len() > DOC_MAX_BYTES;
        buf.truncate(DOC_MAX_BYTES);
        let raw = String::from_utf8_lossy(&buf).to_string();
        let mut text = if ctype.to_ascii_lowercase().contains("html") { html_to_text(&raw) } else { raw };
        if cut { text.push_str("\n[…the page was cut at 200 KB]"); }
        return Ok((current, ctype, text));
    }
    Err(format!("The page redirected more than {} times; not followed.", DOC_MAX_REDIRECTS))
}

// ---------------------------------------------------------------- helpers

fn add_flags(b: &mut DataObject, flags: &[String]) {
    let mut a = b.try_get_array("flagged").unwrap_or_else(|_| DataArray::new());
    for f in flags {
        let have = a.objects().iter().any(|x| matches!(x, Data::DString(s) if s == f));
        if !have && a.len() < 50 { a.push_string(f); }
    }
    b.put_array("flagged", a);
}

fn bump(b: &mut DataObject, key: &str) {
    let n = b.try_get_int(key).unwrap_or(0);
    b.put_int(key, n + 1);
}

fn str_arg(args: &DataObject, k: &str) -> String {
    match args.get_property(k) { Data::DString(s) => s, _ => String::new() }
}

pub fn commands_of(lib: &str) -> Vec<String> {
    let store = DataStore::new();
    let mut out = Vec::new();
    if !store.exists(lib, "controls") { return out; }
    for c in store.get_data(lib, "controls").get_object("data").get_array("list").objects() {
        let c = c.object();
        if c.get_string("name") != "api" { continue; }
        let id = c.get_string("id");
        if !store.exists(lib, &id) { continue; }
        let d = store.get_data(lib, &id).get_object("data");
        if let Ok(cmds) = d.try_get_array("cmd") {
            for x in cmds.objects() { out.push(x.object().get_string("name")); }
        }
    }
    out
}

// ---------------------------------------------------------------- tools

pub fn tool_check_mcp(b: &mut DataObject, args: &DataObject) -> Result<String, String> {
    let service = str_arg(args, "service");
    let service = if service.trim().is_empty() { b.get_string("service") } else { service };
    let mut text = String::from("MCP servers already added on this instance (Automations, Connections tab):\n");
    let r = run_cmd("automations", "mcp", "servers", DataObject::new());
    if ok_of(&r) {
        let list = r.try_get_array("servers").unwrap_or_else(|_| DataArray::new());
        if list.len() == 0 { text.push_str("- none\n"); }
        for s in list.objects() {
            let s = s.object();
            let st = s.try_get_object("status").unwrap_or_else(|_| DataObject::new());
            let transport = s.try_get_string("transport").unwrap_or_default();
            let place = if transport == "stdio" { "a program on this machine".to_string() } else { s.try_get_string("url").unwrap_or_default() };
            text.push_str(&format!("- {} ({}, {}; server says it is \"{}\"; state {})\n",
                s.try_get_string("name").unwrap_or_default(), transport, place,
                st.try_get_string("server_name").unwrap_or_default(), st.try_get_string("state").unwrap_or_default()));
        }
    } else {
        text.push_str(&format!("- (couldn't list them: {})\n", msg_of(&r)));
    }
    let registry = agent_setting("CONNECTORS_MCP_REGISTRY", "https://registry.modelcontextprotocol.io/v0/servers");
    if registry != "off" {
        text.push_str(&format!("\nThe public MCP registry, searched for \"{}\":\n", service));
        let mut allowed: Vec<String> = Vec::new();
        if let Some((_, h, _)) = split_url(&registry) { allowed.push(h); } // the operator chose this host
        let q: String = service.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_string() } else { format!("%{:02X}", c as u32 & 0xff) }).collect();
        let sep = if registry.contains('?') { "&" } else { "?" };
        match fetch_text(&format!("{}{}search={}&limit=8", registry, sep, q), &allowed) {
            Ok((_, _, body)) => {
                let mut n = 0;
                if let Ok(j) = DataObject::try_from_string(&body) {
                    if let Ok(list) = j.try_get_array("servers") {
                        for item in list.objects() {
                            let item = item.object();
                            let s = item.try_get_object("server").unwrap_or(item);
                            let mut where_ = Vec::new();
                            if let Ok(rs) = s.try_get_array("remotes") { for x in rs.objects() { if let Data::DObject(_) = x { where_.push(x.object().try_get_string("url").unwrap_or_default()); } } }
                            if let Ok(ps) = s.try_get_array("packages") { for x in ps.objects() { if let Data::DObject(_) = x { where_.push(x.object().try_get_string("identifier").unwrap_or_default()); } } }
                            text.push_str(&format!("- {}: {} [{}]\n", s.try_get_string("name").unwrap_or_default(),
                                clamp_text(&s.try_get_string("description").unwrap_or_default(), 300), where_.join(", ")));
                            n += 1;
                        }
                    }
                }
                if n == 0 { text.push_str("- no matches\n"); }
            }
            Err(e) => text.push_str(&format!("- (the registry couldn't be searched: {})\n", e)),
        }
    }
    let (fenced, flags) = fence("MCP server lists", "list", &text);
    add_flags(b, &flags);
    Ok(fenced)
}

pub fn tool_read_doc(b: &mut DataObject, args: &DataObject) -> Result<String, String> {
    let url = str_arg(args, "url");
    let allowed: Vec<String> = b.try_get_array("allowed_hosts").map(|a| a.objects().iter()
        .filter_map(|x| if let Data::DString(s) = x { Some(s.clone()) } else { None }).collect()).unwrap_or_default();
    bump(b, "pages");
    let (final_url, ctype, text) = fetch_text(&url, &allowed)?;
    let (fenced, flags) = fence(&final_url, &ctype, &text);
    add_flags(b, &flags);
    Ok(fenced)
}

pub fn tool_propose_plan(b: &mut DataObject, args: &DataObject) -> Result<(String, DataObject), String> {
    let plan = check_plan(args, &hashes_of(b))?;
    b.put_object("proposed_plan", plan.clone());
    b.put_boolean("plan_confirmed", false);
    Ok(("The plan is on the person's screen now. Stop here and wait for their answer; nothing can be written until they confirm it.".to_string(), plan))
}

pub fn tool_create_library(b: &mut DataObject, nn_sessionid: &str) -> Result<String, String> {
    let lib = b.get_string("lib");
    let root = instance_root();
    let mut a = DataObject::new();
    a.put_string("lib", &lib);
    // Retry-safe: add_library and add_control leave an existing library or
    // control as it is, so a create_library that failed half-way can run again.
    let r = run_cmd("dev", "code", "add_library", a);
    if !ok_of(&r) { return Err(format!("Couldn't create {}: {}", lib, msg_of(&r))); }
    b.put_boolean("library_started", true);
    bump(b, "writes");
    let repo = root.join("repositories").join(&lib);
    let mut notes: Vec<String> = Vec::new();
    if repo.join(".git").exists() {
        let mut s = DataObject::new();
        s.put_string("name", &lib); s.put_string("path", &repo.to_string_lossy()); s.put_string("origin", "");
        s.put_string("role", "library"); s.put_boolean("autocommit", false); s.put_string("author", ""); s.put_string("nn_sessionid", nn_sessionid);
        let r = run_cmd("dev", "git", "set_repo", s);
        if !ok_of(&r) { return Err(format!("Couldn't turn autocommit off for {}: {}", lib, msg_of(&r))); }
        let crate_dir = repo.join(&lib);
        std::fs::create_dir_all(&crate_dir).map_err(|e| format!("Couldn't make the crate folder: {}", e))?;
        let link = root.join(&lib);
        if !link.exists() { link_dir(&crate_dir, &link).map_err(|e| format!("Couldn't link the crate folder: {}", e))?; }
        let ignore = format!("/{l}/target/\n/{l}/Cargo.lock\n/{l}/src/api.rs\n", l = lib);
        std::fs::write(repo.join(".gitignore"), ignore).map_err(|e| format!("Couldn't write .gitignore: {}", e))?;
        b.put_boolean("has_repo", true);
    } else {
        notes.push("git isn't available here, so the connector has no repo of its own (it lives in data/ only).".to_string());
        b.put_boolean("has_repo", false);
    }
    let mut c = DataObject::new();
    c.put_string("lib", &lib); c.put_string("ctl", "api");
    let r = run_cmd("dev", "code", "add_control", c);
    if !ok_of(&r) { return Err(format!("Couldn't add the api control: {}", msg_of(&r))); }
    // Bring the crate up for itself only: dev.dev.activate_lib would rewrite
    // every FFI crate's src/api.rs (docs/connectors.md §2.6).
    let l2 = lib.clone();
    let _ = std::panic::catch_unwind(move || flowlang::buildrust::build_lib(l2));
    // The builder's default manifest lacks the host's feature wiring; mend it
    // the way dev.dev.activate_lib does.
    let manifest = root.join(&lib).join("Cargo.toml");
    if let Ok(mut m) = std::fs::read_to_string(&manifest) {
        let mut mended = false;
        if !m.contains("serde_support") {
            m = m.replace("[features]", concat!("[features]\n",
                r#"serde_support = ["serde", "serde_json", "flowlang/serde_support", "ndata/serde_support"]"#, "\n",
                r#"python_runtime = ["flowlang/python_runtime"]"#, "\n",
                r#"javascript_runtime = ["flowlang/javascript_runtime"]"#));
            mended = true;
        }
        if !m.contains("[workspace]") {
            m.push_str("\n# Self-contained: not a member of the host checkout's cargo workspace\n[workspace]\n");
            mended = true;
        }
        if mended { std::fs::write(&manifest, m).map_err(|e| format!("Couldn't write the crate manifest: {}", e))?; }
    } else {
        return Err("The builder didn't make the crate's Cargo.toml.".to_string());
    }
    let api = flowlang::builder::api::generate_api_code(&DataStore::new(), &[lib.clone()]);
    std::fs::write(root.join(&lib).join("src").join("api.rs"), api).map_err(|e| format!("Couldn't write the crate's api.rs: {}", e))?;
    let plan = b.try_get_object("plan").unwrap_or_else(|_| DataObject::new());
    let cred = plan.try_get_object("credential").unwrap_or_else(|_| DataObject::new());
    let cred_line = format!("{} (kind {}): {}", cred.try_get_string("name").unwrap_or_default(),
        cred.try_get_string("kind").unwrap_or_default(), cred.try_get_string("how_to_create").unwrap_or_default());
    let (imports, body) = about_template(&lib, &b.get_string("service"), &cred_line);
    let mut u = DataObject::new();
    u.put_string("lib", &lib); u.put_string("ctl", "api"); u.put_string("cmd", "about");
    u.put_string("lang", "rust"); u.put_string("return_type", "FLAT"); u.put_array("params", DataArray::new());
    u.put_string("imports", &imports); u.put_string("code_body", &body);
    u.put_string("label", "connector builder: about"); u.put_string("author", ""); u.put_string("nn_sessionid", nn_sessionid);
    let r = run_cmd("dev", "code", "upsert_command", u);
    if !ok_of(&r) { return Err(format!("The connector's base didn't compile: {}", clamp_text(&msg_of(&r), 3000))); }
    let mut m = DataObject::new();
    m.put_string("lib", &lib); m.put_string("ctl", "api"); m.put_string("cmd", "about");
    m.put_string("desc", &format!("Describes this connector: the service ({}), the credential it needs and where its README is. Holds the shared helpers its commands use (send, fail, ok_reply, service_error, join_url, bearer, need, opt_str). Needs the Automations app. No network.", b.get_string("service")));
    m.put_string("groups", ""); m.put_string("label", ""); m.put_string("author", ""); m.put_string("nn_sessionid", nn_sessionid);
    let _ = run_cmd("dev", "code", "set_command_meta", m);
    if let Err(e) = flowlang::hotswap::load(&lib) { notes.push(format!("(hot-load: {})", e)); }
    b.put_boolean("library_created", true);
    let mut s = format!("Created {lib}: its own repo (repositories/{lib}, autocommit off), the api control, and `about` with the shared helpers (send, fail, ok_reply, service_error, join_url, bearer, need, opt_str). Next: write the confirmed actions with write_command; start each command's imports with `use crate::{lib}::api::about::*;`.", lib = lib);
    for n in notes { s.push(' '); s.push_str(&n); }
    Ok(s)
}

/// Ok((ok, content)): ok false = compile errors for the model to fix.
pub fn tool_write_command(b: &mut DataObject, args: &DataObject, nn_sessionid: &str) -> Result<(bool, String), String> {
    let lib = b.get_string("lib");
    let slug = b.get_string("slug");
    let plan = b.try_get_object("plan").unwrap_or_else(|_| DataObject::new());
    let (cmd, desc, params, imports, body) = check_command(args, &plan, &slug, &hashes_of(b))?;
    bump(b, "writes");
    let mut u = DataObject::new();
    u.put_string("lib", &lib); u.put_string("ctl", "api"); u.put_string("cmd", &cmd);
    u.put_string("lang", "rust"); u.put_string("return_type", "FLAT"); u.put_array("params", params);
    u.put_string("imports", &imports); u.put_string("code_body", &body);
    u.put_string("label", &format!("connector builder: {}", cmd)); u.put_string("author", ""); u.put_string("nn_sessionid", nn_sessionid);
    let r = run_cmd("dev", "code", "upsert_command", u);
    let mut m = DataObject::new();
    m.put_string("lib", &lib); m.put_string("ctl", "api"); m.put_string("cmd", &cmd); m.put_string("desc", &desc);
    m.put_string("groups", ""); m.put_string("label", ""); m.put_string("author", ""); m.put_string("nn_sessionid", nn_sessionid);
    let _ = run_cmd("dev", "code", "set_command_meta", m);
    if !ok_of(&r) {
        let kind = r.try_get_string("kind").unwrap_or_default();
        let msg = msg_of(&r);
        let errs = match msg.find("error[").or_else(|| msg.find("error:")) { Some(i) => msg[i..].to_string(), None => msg };
        if kind == "compile_error" {
            return Ok((false, format!("COMPILE ERRORS in {}. Read them, fix the cause, and write it again:\n{}", cmd, clamp_text(&errs, 6000))));
        }
        return Err(format!("Couldn't write {}: {}", cmd, clamp_text(&errs, 1000)));
    }
    if cmd == format!("test_{}", slug) { b.put_boolean("has_test", true); b.put_boolean("test_ok", false); }
    Ok((true, format!("{} compiled and is live.", cmd)))
}

pub fn tool_read_command(b: &DataObject, args: &DataObject) -> Result<String, String> {
    let cmd = str_arg(args, "cmd");
    check_cmd_name(&cmd).or_else(|e| if cmd == "about" { Ok(()) } else { Err(e) })?;
    let mut a = DataObject::new();
    a.put_string("lib", &b.get_string("lib")); a.put_string("ctl", "api"); a.put_string("cmd", &cmd);
    let r = run_cmd("dev", "code", "read_command", a);
    if !ok_of(&r) { return Err(msg_of(&r)); }
    Ok(clamp_text(&r.to_string(), 12000))
}

pub fn tool_run_test(b: &mut DataObject) -> Result<(bool, String), String> {
    let lib = b.get_string("lib");
    let cmd = format!("test_{}", b.get_string("slug"));
    let r = run_cmd(&lib, "api", &cmd, DataObject::new());
    let all = r.try_get_boolean("all_ok").unwrap_or(false);
    b.put_boolean("test_ok", all);
    if !ok_of(&r) { return Ok((false, format!("{} failed: {}", cmd, clamp_text(&msg_of(&r), 3000)))); }
    let checks = r.try_get_array("checks").map(|a| a.to_string()).unwrap_or_default();
    Ok((all, format!("{}: {}. Checks: {}", cmd, if all { "every check passed" } else { "some checks FAILED" }, clamp_text(&checks, 8000))))
}

pub fn tool_write_readme(b: &mut DataObject, args: &DataObject) -> Result<String, String> {
    let md = str_arg(args, "markdown");
    check_readme(&md, &hashes_of(b))?;
    bump(b, "writes");
    let lib = b.get_string("lib");
    let mut a = DataObject::new();
    a.put_string("lib", &lib); a.put_string("name", "README.md"); a.put_string("content", &md); a.put_string("tempfile", "");
    let r = run_cmd("dev", "code", "write_asset", a);
    if !ok_of(&r) { return Err(format!("Couldn't write the README: {}", msg_of(&r))); }
    b.put_boolean("has_readme", true);
    Ok(format!("README written: /app/asset/{}/README.md", lib))
}

pub fn tool_finish(b: &mut DataObject, args: &DataObject, nn_sessionid: &str) -> Result<DataObject, String> {
    let summary = str_arg(args, "summary");
    if summary.trim().is_empty() { return Err("finish needs a one-paragraph summary.".to_string()); }
    if let Some(p) = secret_problem(&summary, &hashes_of(b)) { return Err(p); }
    if let Some(p) = address_problem(&summary) { return Err(p); }
    if !b.try_get_boolean("test_ok").unwrap_or(false) && !summary.to_ascii_lowercase().contains("test") {
        return Err("The test hasn't passed. Run it until it does, or say in the summary why it doesn't.".to_string());
    }
    let lib = b.get_string("lib");
    let mut out = DataObject::new();
    if b.try_get_boolean("has_repo").unwrap_or(false) {
        let mut paths = DataArray::new();
        paths.push_string("data"); paths.push_string(&lib); paths.push_string(".gitignore");
        let mut a = DataObject::new();
        a.put_string("repo", &lib); a.put_array("paths", paths);
        a.put_string("message", &format!("{}: connector built by the Newbound agent\n\n{}", lib, summary.trim()));
        a.put_string("author", ""); a.put_string("nn_sessionid", nn_sessionid);
        let r = run_cmd("dev", "git", "commit_paths", a);
        if !ok_of(&r) { return Err(format!("Couldn't commit the connector: {}", msg_of(&r))); }
        out.put_boolean("committed", r.try_get_boolean("committed").unwrap_or(false));
        out.put_string("commit", &clamp_text(r.try_get_string("out").unwrap_or_default().lines().next().unwrap_or(""), 200));
    }
    b.put_boolean("finished", true);
    b.put_int("finished_at", now_ms());
    b.put_string("summary", summary.trim());
    let mut cmds = DataArray::new();
    for c in commands_of(&lib) { cmds.push_string(&c); }
    out.put_array("commands", cmds);
    out.put_boolean("test_ok", b.try_get_boolean("test_ok").unwrap_or(false));
    out.put_string("readme", &format!("/app/asset/{}/README.md", lib));
    out.put_array("flagged", b.try_get_array("flagged").unwrap_or_else(|_| DataArray::new()));
    if let Ok(p) = b.try_get_object("plan") { out.set_property("credential", p.get_property("credential")); }
    Ok(out)
}

pub fn str_arg_pub(args: &DataObject, k: &str) -> String { str_arg(args, k) }

pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["build", "tool", "args", "nn_sessionid"] {
        if !o.has(p) {
            let mut e = DataObject::new();
            e.put_string("status", "err");
            e.put_string("msg", &format!("missing required parameter: {}", p));
            let mut result_obj = DataObject::new();
            result_obj.put_object("a", e);
            return result_obj;
        }
    }
    let ax = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        let arg_0: String = o.get_string("build");
        let arg_1: String = o.get_string("tool");
        let arg_2: Data = o.get_property("args");
        let arg_3: String = o.get_string("nn_sessionid");
        call(arg_0, arg_1, arg_2, arg_3)
    }));
    match ax {
        Ok(ax) => {
            let mut result_obj = DataObject::new();
    result_obj.put_object("a", ax);
            result_obj
        }
        Err(err) => {
            let mut err_obj = DataObject::new();
            err_obj.put_string("status", "err");

            let msg = if let Some(s) = err.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = err.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic occurred".to_string()
            };

            err_obj.put_string("msg", &msg);
            // Wrapped in the same `a` envelope a successful return uses.
            // Unwrapped, callers that unpack the envelope (newbound's
            // format_result, for one) report an opaque 500 — "Not an object:
            // DString(\"err\")" — instead of this message.
            let mut result_obj = DataObject::new();
            result_obj.put_object("a", err_obj);
            result_obj
        }
    }
}

pub fn call(build: String, tool: String, args: Data, nn_sessionid: String) -> DataObject {
let mut b = match owned_build(&build, &nn_sessionid) { Ok(b) => b, Err(e) => return reply_err(&e) };
let tool = tool.trim().to_string();
let args = match args {
    Data::DObject(_) => args.object(),
    Data::DString(s) if s.trim().is_empty() => DataObject::new(),
    Data::DString(s) => match DataObject::try_from_string(&s) { Ok(o) => o, Err(_) => return reply_err("args must be a JSON object.") },
    Data::DNull => DataObject::new(),
    _ => return reply_err("args must be a JSON object."),
};
if let Err(e) = gate(&tool, &b) {
    log_call(&mut b, &tool, "refused by policy", false);
    let _ = save_build(&b);
    return reply_err(&e);
}
let target = match tool.as_str() {
    "read_doc" => str_arg_pub(&args, "url"),
    "write_command" | "read_command" => str_arg_pub(&args, "cmd"),
    _ => String::new(),
};
let result: Result<DataObject, String> = match tool.as_str() {
    "check_mcp" => tool_check_mcp(&mut b, &args).map(|t| reply_tool(true, &t)),
    "read_doc" => tool_read_doc(&mut b, &args).map(|t| reply_tool(true, &t)),
    "propose_plan" => tool_propose_plan(&mut b, &args).map(|(t, p)| { let mut o = reply_tool(true, &t); o.put_object("plan", p); o }),
    "create_library" => tool_create_library(&mut b, &nn_sessionid).map(|t| reply_tool(true, &t)),
    "write_command" => tool_write_command(&mut b, &args, &nn_sessionid).map(|(ok, t)| reply_tool(ok, &t)),
    "read_command" => tool_read_command(&b, &args).map(|t| reply_tool(true, &t)),
    "run_test" => tool_run_test(&mut b).map(|(ok, t)| reply_tool(ok, &t)),
    "write_readme" => tool_write_readme(&mut b, &args).map(|t| reply_tool(true, &t)),
    "finish" => tool_finish(&mut b, &args, &nn_sessionid).map(|r| {
        let mut o = reply_tool(true, &format!("Finished and committed. Now report to the person. Facts: {}", r.to_string()));
        o.put_object("report", r); o }),
    _ => Err("unknown tool".to_string()),
};
match result {
    Ok(o) => {
        log_call(&mut b, &tool, &target, o.try_get_boolean("ok").unwrap_or(true));
        if let Err(e) = save_build(&b) { return reply_err(&e); }
        o
    }
    Err(e) => {
        log_call(&mut b, &tool, &target, false);
        let _ = save_build(&b);
        reply_err(&e)
    }
}

}
