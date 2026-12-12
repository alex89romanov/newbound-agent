use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use ndata::data::Data;
use flowlang::datastore::DataStore;
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};

fn ap_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    format!("{:016x}", h)
}
fn ap_claim_addr(home: &str, claim: &str) -> String { format!("claim~{}", ap_hash(&format!("{}|{}", home, claim.trim()))) }
fn ap_s(o: &DataObject, k: &str) -> String {
    if o.has(k) && o.get_property(k).is_string() { o.get_string(k) } else { String::new() }
}
fn ap_clip(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n { format!("{}…", t) } else { t }
}
fn ap_edge(edges: &mut DataArray, f: &str, t: &str, k: &str) {
    let mut e = DataObject::new();
    e.put_string("f", f);
    e.put_string("t", t);
    e.put_string("k", k);
    edges.push_object(e);
}
// lib.ctl addresses named in free text, resolved against the controls this instance holds.
fn ap_mentions(text: &str, ctls: &HashSet<String>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for tok in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')) {
        if !tok.contains('.') { continue; }
        let segs: Vec<&str> = tok.split('.').filter(|s| !s.is_empty()).collect();
        if segs.len() < 2 { continue; }
        let a = format!("{}.{}", segs[0], segs[1]);
        if ctls.contains(&a) { v.push(a); }
    }
    v.sort();
    v.dedup();
    v
}
pub fn execute(_: DataObject) -> DataObject {
    use std::panic;
    let ax = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        atlas_provide()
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

pub fn atlas_provide() -> DataObject {
// The agent library's atlas provider (contract: a control's `atlas` facet names
// this command; atlas.atlas.graph calls it by name). Returns {nodes, edges} in
// the atlas node/edge shape. Read-only.
let store = DataStore::new();
let mut nodes = DataArray::new();
let mut edges = DataArray::new();

// every control this instance holds: (lib, ctl, id)
let mut all: Vec<(String, String, String)> = Vec::new();
let mut ctls: HashSet<String> = HashSet::new();
let mut libs: HashSet<String> = HashSet::new();
let lib_list = catch_unwind(|| {
    let ls = crate::api::new().app.app.libs();
    let mut ids = Vec::new();
    for i in 0..ls.len() {
        let e = ls.get_property(i);
        ids.push(if e.is_object() { e.object().get_string("id") } else { Data::as_string(e) });
    }
    ids
}).unwrap_or_default();
for lib in lib_list {
    if lib.is_empty() || lib.contains('/') || lib.contains("..") { continue; }
    libs.insert(lib.clone());
    if !store.exists(&lib, "controls") { continue; }
    let got = catch_unwind(AssertUnwindSafe(|| {
        let mut p = Vec::new();
        let c = store.get_data(&lib, "controls").get_object("data");
        if c.has("list") && c.get_property("list").is_array() {
            let list = c.get_array("list");
            for j in 0..list.len() {
                let it = list.get_property(j);
                if !it.is_object() { continue; }
                let it = it.object();
                let (n, id) = (ap_s(&it, "name"), ap_s(&it, "id"));
                if !n.is_empty() && !id.is_empty() { p.push((n, id)); }
            }
        }
        p
    }));
    for (n, id) in got.unwrap_or_default() {
        ctls.insert(format!("{}.{}", lib, n));
        all.push((lib.clone(), n, id));
    }
}

// ---- claims: one node per live claim, homed on the domain that holds it ----
let mut claim_n = 0i64;
let mut stale_n = 0i64;
let mut rel_n = 0i64;
let mut domains = 0i64;
let mut have: HashSet<String> = HashSet::new();
for (lib, ctl, id) in &all {
    let home = format!("{}.{}", lib, ctl);
    if home == "kb.plan" { continue; }   // the plan board is intent, not belief
    let overlay = std::path::Path::new(&format!("runtime/agent/memory-overlay/{}.jsonl", home)).exists();
    let has_facet = catch_unwind(AssertUnwindSafe(|| {
        store.exists(lib, id) && store.get_data(lib, id).get_object("data").has("memory")
    })).unwrap_or(false);
    if !overlay && !has_facet { continue; }
    let (l2, c2) = (lib.clone(), ctl.clone());
    let r = match catch_unwind(move || crate::agent::memorypane::claims::claims(l2, c2)) { Ok(r) => r, Err(_) => continue };
    if ap_s(&r, "status") != "ok" || !r.has("claims") { continue; }
    domains += 1;
    let cs = r.get_array("claims");
    for i in 0..cs.len() {
        let c = cs.get_object(i);
        if c.has("superseded") && c.get_boolean("superseded") { continue; }
        let text = ap_s(&c, "claim");
        if text.trim().is_empty() { continue; }
        let a = ap_claim_addr(&home, &text);
        if !have.insert(a.clone()) { continue; }
        let stale = c.has("stale") && c.get_boolean("stale");
        let checked = c.has("stale_checked") && c.get_boolean("stale_checked");
        let mut n = DataObject::new();
        n.put_string("a", &a);
        n.put_string("k", "claim");
        n.put_string("l", &ap_clip(&text, 72));
        n.put_string("lib", lib);
        n.put_string("ctl", ctl);
        n.put_string("d", &ap_clip(&text, 400));
        n.put_int("s", (text.len() + ap_s(&c, "detail").len()) as i64);
        n.put_boolean("stale", stale);
        n.put_boolean("stale_checked", checked);
        for k in ["confidence", "tags", "author", "origin", "subject"] {
            let v = ap_s(&c, k);
            if !v.is_empty() { n.put_string(k, &v); }
        }
        if c.has("time") { n.put_int("time", c.try_get_int("time").unwrap_or(0)); }
        ap_edge(&mut edges, &home, &a, "contains");
        if let Ok(src) = c.try_get_object("source") {
            let (sl, sc, sf) = (ap_s(&src, "lib"), ap_s(&src, "ctl"), ap_s(&src, "facet"));
            if !sl.is_empty() && !sc.is_empty() && !sf.is_empty() {
                let t = format!("{}.{}#{}", sl, sc, sf);
                n.put_string("source", &t);
                ap_edge(&mut edges, &a, &t, "source");
            } else if src.has("repo") && src.has("path") {
                n.put_string("source", &format!("{}/{}", ap_s(&src, "repo"), ap_s(&src, "path")));
            } else if src.has("doc") {
                n.put_string("source", &ap_s(&src, "doc"));
            }
        }
        let subj = ap_s(&c, "subject");
        if !subj.is_empty() && subj != home {
            let segs: Vec<&str> = subj.split('.').collect();
            let two = if segs.len() >= 2 { format!("{}.{}", segs[0], segs[1]) } else { String::new() };
            if ctls.contains(&two) { if two != home { ap_edge(&mut edges, &a, &two, "about"); } }
            else if libs.contains(segs[0]) { ap_edge(&mut edges, &a, segs[0], "about"); }
        }
        // a relation claim (rel: {from, to, kind}) is a hand-drawn link: the claim
        // is the record, the edge from -> to is what it says. atlas.graph drops
        // the edge when either end is not a node of this instance.
        if let Ok(rel) = c.try_get_object("rel") {
            let (rf, rt) = (ap_s(&rel, "from"), ap_s(&rel, "to"));
            let mut rk: String = ap_s(&rel, "kind").chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-').take(24).collect();
            if rk.is_empty() || rk == "contains" { rk = "relates".to_string(); }
            if !rf.is_empty() && !rt.is_empty() && rf != rt && !rf.contains(':') && !rt.contains(':') {
                n.put_string("rel_from", &rf);
                n.put_string("rel_to", &rt);
                n.put_string("rel_kind", &rk);
                ap_edge(&mut edges, &rf, &rt, &rk);
                rel_n += 1;
            }
        }
        if stale { stale_n += 1; }
        claim_n += 1;
        nodes.push_object(n);
    }
}

// ---- traces: claim-to-claim edges from the overlay's curation traces ----
let mut trace_edges = 0i64;
let mut unheld = 0i64;
let mut seen_e: HashSet<String> = HashSet::new();
if let Ok(rd) = std::fs::read_dir("runtime/agent/memory-overlay") {
    let mut files: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".traces.jsonl")).collect();
    files.sort();
    for f in files {
        let home = f.trim_end_matches(".traces.jsonl").to_string();
        let txt = std::fs::read_to_string(format!("runtime/agent/memory-overlay/{}", f)).unwrap_or_default();
        for ln in txt.lines() {
            let ln = ln.trim();
            if !ln.starts_with('{') { continue; }
            let o = match DataObject::try_from_string(ln) { Ok(o) => o, Err(_) => continue };
            let (inp, tgt, rel) = (ap_s(&o, "input_claim"), ap_s(&o, "target"), ap_s(&o, "relation"));
            if inp.is_empty() || tgt.is_empty() || rel.is_empty() || rel == "novel" { continue; }
            let (fa, ta) = (ap_claim_addr(&home, &inp), ap_claim_addr(&home, &tgt));
            if fa == ta || !have.contains(&ta) { continue; }
            if !have.contains(&fa) {
                // Adjudication never stores a corroborating or contradicting input:
                // it only moves the target's confidence. The input is drawn as a
                // claim the domain does not hold, so the relation has two ends.
                let parts: Vec<&str> = home.splitn(2, '.').collect();
                if parts.len() < 2 { continue; }
                have.insert(fa.clone());
                let mut n = DataObject::new();
                n.put_string("a", &fa);
                n.put_string("k", "claim");
                n.put_string("l", &ap_clip(&inp, 72));
                n.put_string("lib", parts[0]);
                n.put_string("ctl", parts[1]);
                n.put_string("d", &ap_clip(&inp, 400));
                n.put_int("s", inp.len() as i64);
                n.put_boolean("held", false);
                n.put_boolean("stale", false);
                n.put_boolean("stale_checked", false);
                n.put_string("origin", "trace");
                let why = ap_s(&o, "reasoning");
                if !why.is_empty() { n.put_string("reasoning", &ap_clip(&why, 400)); }
                if o.has("time") { n.put_int("time", o.try_get_int("time").unwrap_or(0)); }
                ap_edge(&mut edges, &home, &fa, "contains");
                nodes.push_object(n);
                unheld += 1;
            }
            if !seen_e.insert(format!("{}|{}|{}", fa, ta, rel)) { continue; }
            ap_edge(&mut edges, &fa, &ta, &rel);
            trace_edges += 1;
        }
    }
}

// ---- plan items: intent, with parent edges and the controls they name ----
let mut plan_n = 0i64;
let board = catch_unwind(|| crate::agent::plan::store::board("kb", "plan")).ok();
if let Some(b) = board {
    if b.has("entries") && b.get_property("entries").is_array() {
        let es = b.get_array("entries");
        let mut by_claim: HashMap<String, String> = HashMap::new();
        for i in 0..es.len() {
            let e = es.get_object(i);
            let id = ap_s(&e, "item_id");
            if !id.is_empty() { by_claim.insert(ap_s(&e, "claim").trim().to_string(), format!("plan~{}", id)); }
        }
        let lifes = ["proposed", "accepted", "in-progress", "blocked", "completed", "done", "abandoned"];
        let home_ok = ctls.contains("kb.plan");
        for i in 0..es.len() {
            let e = es.get_object(i);
            let id = ap_s(&e, "item_id");
            if id.is_empty() { continue; }
            let a = format!("plan~{}", id);
            let (claim, detail) = (ap_s(&e, "claim"), ap_s(&e, "detail"));
            let tags = if e.has("tags") { Data::as_string(e.get_property("tags")) } else { String::new() };
            let mut life = String::new();
            for t in tags.split(|c: char| c == ',' || c == '"' || c == '[' || c == ']' || c == ' ') {
                if lifes.contains(&t) { life = t.to_string(); }
            }
            let mut n = DataObject::new();
            n.put_string("a", &a);
            n.put_string("k", "plan");
            n.put_string("l", &ap_clip(&claim, 72));
            n.put_string("lib", "kb");
            n.put_string("ctl", "plan");
            n.put_string("d", &ap_clip(&claim, 400));
            n.put_int("s", (claim.len() + detail.len()) as i64);
            if !life.is_empty() { n.put_string("lifecycle", &life); }
            if e.has("time") { n.put_int("time", e.try_get_int("time").unwrap_or(0)); }
            if home_ok { ap_edge(&mut edges, "kb.plan", &a, "contains"); }
            let parent = ap_s(&e, "parent");
            if !parent.trim().is_empty() {
                if let Some(pa) = by_claim.get(parent.trim()) {
                    if pa != &a { ap_edge(&mut edges, &a, pa, "parent"); n.put_string("parent", pa); }
                }
            }
            for m in ap_mentions(&format!("{} {}", claim, detail), &ctls) {
                if m != "kb.plan" { ap_edge(&mut edges, &a, &m, "mentions"); }
            }
            nodes.push_object(n);
            plan_n += 1;
        }
    }
}

let mut out = DataObject::new();
out.put_int("claims", claim_n);
out.put_int("stale", stale_n);
out.put_int("rel_edges", rel_n);
out.put_int("domains", domains);
out.put_int("trace_edges", trace_edges);
out.put_int("unheld", unheld);
out.put_int("plans", plan_n);
out.put_array("nodes", nodes);
out.put_array("edges", edges);
out
}
