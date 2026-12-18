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
