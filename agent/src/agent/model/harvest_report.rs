use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use flowlang::datastore::DataStore;
use flowlang::flowlang::system::time::time;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["window_days"], || {
        let arg_0: i64 = o.get_int("window_days");
        harvest_report(arg_0)
    })
}

pub fn harvest_report(window_days: i64) -> DataObject {
// agent-model-harvest_report - the gauge cluster, pointed at the
// harvest (harvest H6). One read-only sweep of everything the cycle
// grows: claims by domain and author in the window, the banks' row
// counts, capture volume, the message universe, notions pending the
// owner's audit, wonderings, the garden's act traces, and the
// assembled-context token trend - the syspack-shrinkage gauge, the
// number the whole flywheel exists to push DOWN. What gets MEASURED
// gets grown; this is the measuring.
fn err(msg: String) -> DataObject {
    let mut o = DataObject::new();
    o.put_string("status", "err");
    o.put_string("msg", &msg);
    o
}
if window_days < 1 || window_days > 90 {
    return err("window_days must be 1..=90".to_string());
}
let store = DataStore::new();
let now = time();
let cutoff = now - window_days * 86_400_000;
let root = match store.root.canonicalize().ok()
        .and_then(|r| r.parent().map(|p| p.to_path_buf())) {
    Some(r) => r,
    None => { return err("cannot resolve the checkout root".to_string()); }
};

// ── claims + traces, swept from every library's memory domains ──────
let mut libs: Vec<String> = Vec::new();
if let Ok(rd) = std::fs::read_dir(&store.root) {
    for e in rd.flatten() {
        if e.path().is_dir() {
            if let Ok(n) = e.file_name().into_string() { libs.push(n); }
        }
    }
}
libs.sort();
let mut by_domain = DataObject::new();
let mut by_author = DataObject::new();
let mut claims_in_window = 0i64;
let mut acts = DataObject::new();
let mut notions_pending = 0i64;
for lib in &libs {
    if !store.exists(lib, "controls") { continue; }
    let list = store.get_data(lib, "controls").get_object("data").get_array("list");
    for i in 0..list.len() {
        let item = match list.try_get_object(i) { Ok(x) => x, Err(_) => continue };
        if !item.has("name") || !item.has("id") { continue; }
        let (name, id) = (item.get_string("name"), item.get_string("id"));
        if !store.exists(lib, &id) { continue; }
        let dd = store.get_data(lib, &id).get_object("data");
        let home = format!("{}.{}", lib, name);
        {
            // one-memory-cycle: effective claims = facet (legacy array or
            // JSONL) + instance-local overlay, latest line per claim wins.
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
            let msrc = if dd.has("memory") { dd.get_string("memory").replace('\r', "") } else { String::new() };
            let a = mem_union(&msrc, lib, &name);
            for j in 0..a.len() {
                if let Ok(e) = a.try_get_object(j) {
                    let superseded = e.has("superseded");
                    if lib == "kb" && name == "notions" && !superseded {
                        notions_pending += 1;
                    }
                    let t = if e.has("time") { e.get_int("time") } else { 0 };
                    if t >= cutoff && !superseded {
                        claims_in_window += 1;
                        let c = if by_domain.has(&home) { by_domain.get_int(&home) } else { 0 };
                        by_domain.put_int(&home, c + 1);
                    }
                }
            }
        }
        // authorship lives in the journals, not the entries: count
        // memory-facet patches by author within the window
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
        for pe in patches_since(lib, &id, cutoff - 1) {
            let f = if pe.has("facet") { pe.get_string("facet") } else { String::new() };
            if f == "memory" {
                let author = if pe.has("author") && !pe.get_string("author").is_empty() {
                    pe.get_string("author") } else { "unknown".to_string() };
                let c = if by_author.has(&author) { by_author.get_int(&author) } else { 0 };
                by_author.put_int(&author, c + 1);
            }
        }
        if dd.has("traces") {
            if let Ok(w) = DataObject::try_from_string(&format!("{{\"a\":{}}}", dd.get_string("traces").replace('\r', ""))) {
                if let Ok(a) = w.try_get_array("a") {
                    for j in 0..a.len() {
                        if let Ok(t) = a.try_get_object(j) {
                            let tt = if t.has("time") { t.get_int("time") } else { 0 };
                            if tt >= cutoff {
                                let author = if t.has("author") { t.get_string("author") } else { "unknown".to_string() };
                                let c = if acts.has(&author) { acts.get_int(&author) } else { 0 };
                                acts.put_int(&author, c + 1);
                            }
                        }
                    }
                }
            }
        }
        // one-memory-cycle (A2): new curation traces live in the
        // instance-local log; the facet block above keeps counting
        // pre-cycle history.
        let tf = format!("runtime/agent/memory-overlay/{}.{}.traces.jsonl", lib, name);
        for ln in std::fs::read_to_string(&tf).unwrap_or_default().lines() {
            let ln = ln.trim();
            if !ln.starts_with('{') { continue; }
            if let Ok(t) = DataObject::try_from_string(ln) {
                let tt = if t.has("time") { t.get_int("time") } else { 0 };
                if tt >= cutoff {
                    let author = if t.has("author") { t.get_string("author") } else { "unknown".to_string() };
                    let c = if acts.has(&author) { acts.get_int(&author) } else { 0 };
                    acts.put_int(&author, c + 1);
                }
            }
        }
    }
}

// ── the banks ───────────────────────────────────────────────────────
let mut banks = DataArray::new();
if store.exists("runtime", "datasets") {
    let d = store.get_data("runtime", "datasets").get_object("data");
    if d.has("list") {
        let list = d.get_array("list");
        for i in 0..list.len() {
            if let Ok(m) = list.try_get_object(i) {
                let mut b = DataObject::new();
                b.put_string("name", &m.get_string("name"));
                b.put_string("kind", &(if m.has("kind") { m.get_string("kind") } else { String::new() }));
                b.put_int("rows", if m.has("rows") { m.get_int("rows") } else { 0 });
                banks.push_object(b);
            }
        }
    }
}

// ── capture volume + the message universe ───────────────────────────
let mut capture_rows = 0i64;
let cap_dir = root.join("runtime").join("agent").join("model").join("capture");
if let Ok(rd) = std::fs::read_dir(&cap_dir) {
    for e in rd.flatten() {
        if let Ok(text) = std::fs::read_to_string(e.path()) {
            capture_rows += text.lines().filter(|l| !l.trim().is_empty()).count() as i64;
        }
    }
}
let mut msg_total = 0i64;
let mut msg_by_venue = DataObject::new();
if let Ok(text) = std::fs::read_to_string(root.join("runtime").join("agent").join("msg").join("index.jsonl")) {
    for ln in text.lines() {
        if ln.trim().is_empty() { continue; }
        msg_total += 1;
        if let Ok(r) = DataObject::try_from_string(ln) {
            if r.has("venue") {
                let v = r.get_string("venue");
                let c = if msg_by_venue.has(&v) { msg_by_venue.get_int(&v) } else { 0 };
                msg_by_venue.put_int(&v, c + 1);
            }
        }
    }
}

// ── wonderings ──────────────────────────────────────────────────────
let mut wonderings = DataArray::new();
if store.exists("runtime", "wonderings") {
    let d = store.get_data("runtime", "wonderings").get_object("data");
    if d.has("list") {
        let list = d.get_array("list");
        for i in 0..list.len() {
            if let Ok(w) = list.try_get_object(i) {
                if w.has("q") { wonderings.push_string(&w.get_string("q")); }
            }
        }
    }
}

// ── the syspack gauge: assembled-context tokens per purpose ─────────
let mut ctx_calls = 0i64;
let mut ctx_by_purpose = DataObject::new();
if let Ok(text) = std::fs::read_to_string(root.join("runtime").join("agent").join("model").join("metrics.jsonl")) {
    for ln in text.lines() {
        if !ln.contains("\"kind\":\"context\"") { continue; }
        if let Ok(r) = DataObject::try_from_string(ln) {
            let t = if r.has("t") { r.get_int("t") } else { 0 };
            if t < cutoff { continue; }
            ctx_calls += 1;
            let p = if r.has("purpose") { r.get_string("purpose") } else { "?".to_string() };
            let tok = if r.has("tokens") { r.get_int("tokens") } else { 0 };
            let mut row = if ctx_by_purpose.has(&p) { ctx_by_purpose.get_object(&p) } else {
                let mut x = DataObject::new();
                x.put_int("calls", 0);
                x.put_int("tokens_sum", 0);
                x
            };
            row.put_int("calls", row.get_int("calls") + 1);
            row.put_int("tokens_sum", row.get_int("tokens_sum") + tok);
            ctx_by_purpose.put_object(&p, row);
        }
    }
}
// averages, not sums: the gauge is tokens-per-good-answer
for p in ctx_by_purpose.clone().keys() {
    let mut row = ctx_by_purpose.get_object(&p);
    let calls = row.get_int("calls");
    if calls > 0 { row.put_int("tokens_avg", row.get_int("tokens_sum") / calls); }
    ctx_by_purpose.put_object(&p, row);
}

let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_int("window_days", window_days);
o.put_int("claims", claims_in_window);
o.put_object("claims_by_domain", by_domain);
o.put_object("memory_writes_by_author", by_author);
o.put_object("acts", acts);
o.put_int("notions_pending", notions_pending);
o.put_array("wonderings", wonderings);
o.put_array("banks", banks);
o.put_int("capture_rows", capture_rows);
o.put_int("messages", msg_total);
o.put_object("messages_by_venue", msg_by_venue);
o.put_int("context_calls", ctx_calls);
o.put_object("context_by_purpose", ctx_by_purpose);
o

}
