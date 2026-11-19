use ndata::dataobject::DataObject;
use ndata::data::Data;
use ndata::dataarray::DataArray;
use flowlang::datastore::DataStore;
use crate::agent::connectors::tools::*;

fn api_commands(store: &DataStore, lib: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !store.exists(lib, "controls") { return out; }
    for c in store.get_data(lib, "controls").get_object("data").get_array("list").objects() {
        let c = c.object();
        if c.get_string("name") != "api" { continue; }
        let id = c.get_string("id");
        if !store.exists(lib, &id) { continue; }
        if let Ok(cmds) = store.get_data(lib, &id).get_object("data").try_get_array("cmd") {
            for x in cmds.objects() { out.push(x.object().get_string("name")); }
        }
    }
    out
}

fn model_name() -> String {
    let rt = (|| -> Option<DataObject> {
        DataStore::globals().try_get_object("system").ok()?.try_get_object("apps").ok()?
            .try_get_object("agent").ok()?.try_get_object("runtime").ok()
    })();
    let rt = match rt { Some(r) => r, None => return String::new() };
    let llm = rt.try_get_string("LLM").unwrap_or_default();
    if !llm.trim().is_empty() { return llm.trim().to_string(); }
    if !rt.try_get_string("VLLM_URL").unwrap_or_default().trim().is_empty() { return "VLLM".to_string(); }
    String::new()
}

pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["nn_sessionid"] {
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
        let arg_0: String = o.get_string("nn_sessionid");
        list(arg_0)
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

pub fn list(nn_sessionid: String) -> DataObject {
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

}
