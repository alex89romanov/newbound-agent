let _ = &nn_sessionid;
let store = DataStore::new();
// newest build record per library
let mut builds: std::collections::HashMap<String, DataObject> = std::collections::HashMap::new();
if let Ok(rd) = std::fs::read_dir(builds_dir()) {
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if !n.ends_with(".json") || n.starts_with('.') { continue; }
        if let Ok(s) = std::fs::read_to_string(e.path()) {
            if let Ok(b) = DataObject::try_from_string(&s) {
                let lib = b.try_get_string("lib").unwrap_or_default();
                let newer = builds.get(&lib).map(|o| o.try_get_int("created").unwrap_or(0) < b.try_get_int("created").unwrap_or(0)).unwrap_or(true);
                if newer { builds.insert(lib, b); }
            }
        }
    }
}
let mut libs: Vec<String> = Vec::new();
if let Ok(rd) = std::fs::read_dir(&store.root) {
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with("conn_") && store.exists(&n, "controls") { libs.push(n); }
    }
}
libs.sort();
let mut list = DataArray::new();
for lib in libs {
    let cmds = api_commands(&store, &lib);
    let mut actions = DataArray::new();
    for c in &cmds { if c != "about" && c != "ping" && !c.starts_with("test_") { actions.push_string(c); } }
    let mut o = DataObject::new();
    o.put_string("lib", &lib);
    let b = builds.get(&lib);
    let service = b.map(|b| b.try_get_string("service").unwrap_or_default()).filter(|s| !s.is_empty())
        .unwrap_or_else(|| slug_of(&lib).replace('_', " "));
    o.put_string("service", &service);
    o.put_int("actions", actions.len() as i64);
    o.put_array("commands", actions);
    o.put_boolean("has_test", cmds.iter().any(|c| c.starts_with("test_")));
    o.put_boolean("readme", store.root.join(&lib).join("_ASSETS").join("README.md").exists());
    match b {
        Some(b) => {
            o.put_boolean("finished", b.try_get_boolean("finished").unwrap_or(false));
            o.put_boolean("test_ok", b.try_get_boolean("test_ok").unwrap_or(false));
            o.put_int("time", b.try_get_int("finished_at").or_else(|_| b.try_get_int("created")).unwrap_or(0));
            if let Ok(p) = b.try_get_object("plan") {
                if let Ok(c) = p.try_get_object("credential") { o.put_string("credential", &c.try_get_string("name").unwrap_or_default()); }
            }
        }
        None => { o.put_boolean("finished", true); o.put_null("test_ok"); o.put_int("time", 0); }
    }
    list.push_object(o);
}
let mut out = DataObject::new();
out.put_string("status", "ok");
out.put_array("connectors", list);
out.put_string("model", &model_name());
out
