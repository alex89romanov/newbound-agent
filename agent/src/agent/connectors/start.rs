use ndata::dataobject::DataObject;
use ndata::data::Data;
use ndata::dataarray::DataArray;
use flowlang::datastore::DataStore;
use crate::agent::connectors::tools::*;

fn opt_text(d: &Data) -> String {
    match d { Data::DString(s) => s.trim().to_string(), _ => String::new() }
}

/// The build prompt (the agent.connectors `prompt` facet).
pub fn build_prompt() -> Result<String, String> {
    let store = DataStore::new();
    let list = store.get_data("agent", "controls").get_object("data").get_array("list");
    let mut id = String::new();
    for c in list.objects() {
        let c = c.object();
        if c.get_string("name") == "connectors" { id = c.get_string("id"); }
    }
    if id.is_empty() || !store.exists("agent", &id) { return Err("The agent.connectors control is missing.".to_string()); }
    let d = store.get_data("agent", &id).get_object("data");
    let p = d.try_get_string("prompt").unwrap_or_default();
    if p.trim().is_empty() { return Err("The connector build prompt (agent.connectors prompt facet) is empty.".to_string()); }
    Ok(p)
}

pub fn new_build_id() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let seed = format!("{}:{:?}:{:p}", n, std::thread::current().id(), &n);
    format!("cb{}", &sha256_hex(seed.as_bytes())[..18])
}

pub fn url_host(u: &str) -> Result<String, String> {
    let found = urls_in(u);
    match found.first() {
        Some((_, host, false)) if !host.is_empty() && u.trim().to_ascii_lowercase().starts_with("http") => Ok(host.clone()),
        Some((_, _, true)) => Err("Leave the user name and password out of the address; credentials go on the Credentials tab.".to_string()),
        _ => Err(format!("\"{}\" isn't an http(s) address.", u)),
    }
}

pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["service", "goal", "docs_url", "base_url", "nn_sessionid"] {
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
        let arg_0: String = o.get_string("service");
        let arg_1: String = o.get_string("goal");
        let arg_2: Data = o.get_property("docs_url");
        let arg_3: Data = o.get_property("base_url");
        let arg_4: String = o.get_string("nn_sessionid");
        start(arg_0, arg_1, arg_2, arg_3, arg_4)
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

pub fn start(service: String, goal: String, docs_url: Data, base_url: Data, nn_sessionid: String) -> DataObject {
let who = match session_user(&nn_sessionid) { Some(u) => u, None => return reply_err("Sign in as an admin to build a connector.") };
let slug = match service_slug(&service) { Ok(s) => s, Err(e) => return reply_err(&e) };
let lib = lib_for(&slug);
let root = instance_root();
if DataStore::new().exists(&lib, "controls") || root.join("data").join(&lib).exists()
    || root.join("repositories").join(&lib).exists() || root.join(&lib).exists() {
    return reply_err(&format!("A library named {} already exists on this instance. Use another service name, or remove the old connector first.", lib));
}
let goal = goal.trim().to_string();
if goal.is_empty() { return reply_err("Say what the connector should do."); }
if goal.len() > 4000 { return reply_err("Keep \"what it should do\" under 4000 characters."); }
let docs = opt_text(&docs_url);
let base = opt_text(&base_url);
let mut hosts = DataArray::new();
for u in [&docs, &base] {
    if u.is_empty() { continue; }
    match url_host(u) { Ok(h) => hosts.push_string(&h), Err(e) => return reply_err(&e) }
}
let prompt = match build_prompt() { Ok(p) => fill_prompt(&p, service.trim(), &lib), Err(e) => return reply_err(&e) };
let first = request_message(service.trim(), &lib, &goal, &docs, &base);

let mut b = DataObject::new();
let id = new_build_id();
b.put_string("id", &id);
b.put_string("owner", &who);
b.put_string("service", service.trim());
b.put_string("slug", &slug);
b.put_string("lib", &lib);
b.put_string("goal", &mask_runs(&goal));
b.put_string("docs_url", &docs);
b.put_string("base_url", &base);
b.put_array("allowed_hosts", hosts);
b.put_int("created", now_ms());
b.put_int("writes", 0);
b.put_int("pages", 0);
for k in ["plan_confirmed", "library_created", "has_test", "finished"] { b.put_boolean(k, false); }
b.put_array("typed", DataArray::new());
add_hashes(&mut b, &typed_hashes(&format!("{}\n{}\n{}\n{}", service, goal, docs, base)));
b.put_array("flagged", DataArray::new());
b.put_array("log", DataArray::new());
if let Err(e) = save_build(&b) { return reply_err(&e); }

let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_string("build", &id);
o.put_string("lib", &lib);
o.put_string("prompt", &prompt);
o.put_string("first_message", &first);
o.put_array("tools", tool_defs());
o.put_int("rounds_per_turn", MAX_ROUNDS);
o

}
