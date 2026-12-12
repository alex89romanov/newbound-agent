use ndata::dataobject::DataObject;
use flowlang::datastore::DataStore;
use flowlang::flowlang::system::time::time;
use flowlang::flowlang::system::system_call::system_call;
use ndata::data::Data;
use ndata::dataarray::DataArray;

pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["lib", "domain", "entry", "author"], || {
        let arg_0: String = o.get_string("lib");
        let arg_1: String = o.get_string("domain");
        let arg_2: DataObject = o.get_object("entry");
        let arg_3: String = o.get_string("author");
        remember(arg_0, arg_1, arg_2, arg_3)
    })
}

pub fn remember(lib: String, domain: String, entry: DataObject, author: String) -> DataObject {
// name -> id via the library's controls index. Self-contained: a dylib
// command borrows nothing from newbound_core.
fn lookup_ctl_id(lib: &str, name: &str) -> String {
    let store = DataStore::new();
    if !store.exists(lib, "controls") { return String::new(); }
    let rec = store.get_data(lib, "controls").get_object("data");
    if !rec.has("list") { return String::new(); }
    for c in rec.get_array("list").objects() {
        let c = c.object();
        if c.has("name") && c.get_string("name") == name {
            return c.get_string("id");
        }
    }
    String::new()
}

// remember - append ONE validated entry to a memory domain (docs/memory.md).
// The agent's write path: the semantic operation is "append this object",
// so the text surgery lives HERE, not in the model. Validates shape (claim
// required and atomic; known fields typed; the confidence vocabulary),
// stamps `time` when absent, and AUTO-STAMPS a facet-pointer source's hash
// by reading the referent at write time - the staleness mechanism needs no
// discipline from the caller. Parses the whole facet and refuses to touch
// a malformed one, so a fumbled prior write can never be compounded here.
// Journaled like every facet write, label "memory: <claim>". The
// serializer is canonical (2-space, fixed field order, extras sorted) -
// the FIRST remember on a hand- or script-seeded domain may reorder old
// entries' fields once; byte-stable after that.
// One-memory-cycle (A1): a deposit aimed at a SHIPPED domain (data/<lib>
// tracked inside a registered git repo) lands in the instance-local
// OVERLAY (runtime/agent/memory-overlay/<lib>.<ctl>.jsonl) instead of the
// committed facet - recall reads the union immediately; promote is the
// only door to shipped bytes. Local libraries (kb, scratch, anything
// untracked) keep the in-place path, so normal operation never dirties
// a tracked repo.
fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
fn val(d: Data, ind: usize) -> String {
    match d {
        Data::DString(s) => format!("\"{}\"", esc(&s)),
        Data::DInt(i) => format!("{}", i),
        Data::DFloat(f) => format!("{}", f),
        Data::DBoolean(b) => format!("{}", b),
        Data::DNull => "null".to_string(),
        Data::DObject(r) => obj(DataObject::get(r), ind),
        Data::DArray(r) => {
            let a = DataArray::get(r);
            if a.len() == 0 { return "[]".to_string(); }
            let pad = "  ".repeat(ind + 1);
            let mut out = String::from("[");
            for i in 0..a.len() {
                if i > 0 { out.push(','); }
                out.push_str(&format!("\n{}{}", pad, val(a.get_property(i), ind + 1)));
            }
            out.push_str(&format!("\n{}]", "  ".repeat(ind)));
            out
        }
        _ => "null".to_string(),
    }
}
fn obj(o: DataObject, ind: usize) -> String {
    // Canonical field order: the entry shape first, then pointer fields,
    // then anything else sorted - hash-backed ndata loses file order, so
    // a fixed order is what makes rewrites diff cleanly.
    let canon = ["claim", "detail", "tags", "source", "confidence", "time",
                 "lib", "ctl", "facet", "hash", "doc", "repo", "path", "commit"];
    let mut keys: Vec<String> = canon.iter().filter(|k| o.has(k)).map(|s| s.to_string()).collect();
    let mut extra: Vec<String> = o.get_keys().into_iter()
        .filter(|k| !canon.contains(&k.as_str())).collect();
    extra.sort();
    keys.extend(extra);
    if keys.is_empty() { return "{}".to_string(); }
    let pad = "  ".repeat(ind + 1);
    let mut out = String::from("{");
    let mut first = true;
    for k in &keys {
        if !first { out.push(','); }
        first = false;
        out.push_str(&format!("\n{}\"{}\": {}", pad, esc(k), val(o.get_property(k), ind + 1)));
    }
    out.push_str(&format!("\n{}}}", "  ".repeat(ind)));
    out
}
fn jval(d: Data) -> String {
    match d {
        Data::DString(s) => format!("\"{}\"", esc(&s)),
        Data::DInt(i) => format!("{}", i),
        Data::DFloat(f) => format!("{}", f),
        Data::DBoolean(b) => format!("{}", b),
        Data::DNull => "null".to_string(),
        Data::DObject(r) => jobj(DataObject::get(r)),
        Data::DArray(r) => {
            let a = DataArray::get(r);
            let mut out = String::from("[");
            for i in 0..a.len() {
                if i > 0 { out.push_str(", "); }
                out.push_str(&jval(a.get_property(i)));
            }
            out.push(']');
            out
        }
        _ => "null".to_string(),
    }
}
fn jobj(o: DataObject) -> String {
    // obj()'s JSONL twin: the same canonical field order, on ONE line -
    // the unit the overlay appends and promote ships (B2).
    let canon = ["claim", "detail", "tags", "source", "confidence", "time",
                 "lib", "ctl", "facet", "hash", "doc", "repo", "path", "commit"];
    let mut keys: Vec<String> = canon.iter().filter(|k| o.has(k)).map(|s| s.to_string()).collect();
    let mut extra: Vec<String> = o.get_keys().into_iter()
        .filter(|k| !canon.contains(&k.as_str())).collect();
    extra.sort();
    keys.extend(extra);
    let mut out = String::from("{");
    let mut first = true;
    for k in &keys {
        if !first { out.push_str(", "); }
        first = false;
        out.push_str(&format!("\"{}\": {}", esc(k), jval(o.get_property(k))));
    }
    out.push('}');
    out
}
fn overlay_file(lib: &str, ctl: &str) -> String {
    format!("runtime/agent/memory-overlay/{}.{}.jsonl", lib, ctl)
}
fn parse_entries(src: &str) -> DataArray {
    // both facet formats: legacy pretty JSON array, or JSONL (B2)
    let t = src.trim();
    let mut out = DataArray::new();
    if t.is_empty() { return out; }
    if t.starts_with('[') {
        if let Ok(w) = DataObject::try_from_string(&format!("{{\"a\":{}}}", t)) {
            if let Ok(a) = w.try_get_array("a") {
                for i in 0..a.len() {
                    if let Ok(o) = a.try_get_object(i) { out.push_object(o); }
                }
            }
        }
        return out;
    }
    for ln in t.lines() {
        let ln = ln.trim();
        if ln.is_empty() || !ln.starts_with('{') { continue; }
        if let Ok(o) = DataObject::try_from_string(ln) { out.push_object(o); }
    }
    out
}
fn apply_overlay(base: DataArray, lib: &str, ctl: &str) -> DataArray {
    let txt = std::fs::read_to_string(overlay_file(lib, ctl)).unwrap_or_default();
    if txt.trim().is_empty() { return base; }
    let mut v: Vec<DataObject> = Vec::new();
    for i in 0..base.len() {
        if let Ok(o) = base.try_get_object(i) { v.push(o); }
    }
    for ln in txt.lines() {
        let ln = ln.trim();
        if ln.is_empty() || !ln.starts_with('{') { continue; }
        if let Ok(o) = DataObject::try_from_string(ln) {
            if !o.has("claim") { continue; }
            let c = o.get_string("claim");
            let mut hit = false;
            for e in v.iter_mut() {
                if e.has("claim") && e.get_string("claim").trim() == c.trim() {
                    *e = o.clone();
                    hit = true;
                    break;
                }
            }
            if !hit { v.push(o); }
        }
    }
    let mut out = DataArray::new();
    for o in v { out.push_object(o); }
    out
}
fn overlay_append(lib: &str, ctl: &str, entry: DataObject) {
    let _ = std::fs::create_dir_all("runtime/agent/memory-overlay");
    let f = overlay_file(lib, ctl);
    let mut txt = std::fs::read_to_string(&f).unwrap_or_default();
    if !txt.is_empty() && !txt.ends_with('\n') { txt.push('\n'); }
    txt.push_str(&jobj(entry));
    txt.push('\n');
    let _ = std::fs::write(&f, txt);
}
fn shipped(lib: &str) -> bool {
    // SHIPPED = data/<lib> resolves inside a registered repo's working
    // tree (longest match; a symlinked overlay library resolves to its
    // own repo) AND git tracks bytes there. ls-files exits 0 either way -
    // emptiness is the answer; no exit-code or locale parsing.
    let dd = match std::fs::canonicalize(format!("data/{}", lib)) {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return false,
    };
    let mut best = String::new();
    if let Ok(txt) = std::fs::read_to_string("runtime/dev/repos.json") {
        if let Ok(rj) = DataObject::try_from_string(&txt) {
            for (_n, v) in rj.objects() {
                if let Data::DObject(r) = v {
                    let ro = DataObject::get(r);
                    if !ro.has("path") { continue; }
                    if let Ok(b) = std::fs::canonicalize(ro.get_string("path")) {
                        let b = b.to_string_lossy().to_string();
                        if (dd == b || dd.starts_with(&format!("{}/", b))) && b.len() > best.len() {
                            best = b;
                        }
                    }
                }
            }
        }
    }
    if best.is_empty() { return false; }
    let rel = if dd == best { ".".to_string() } else { dd[best.len() + 1..].to_string() };
    let mut a = DataArray::new();
    for s in ["git", "--no-optional-locks", "-C", best.as_str(), "ls-files", "--", rel.as_str()] {
        a.push_string(s);
    }
    let r = system_call(a);
    !r.try_get_string("out").unwrap_or_default().trim().is_empty()
}
fn content_hash(s: &str) -> String {
    // FNV-1a over the \r-normalized source - MUST stay in sync with
    // read_control_facet/patch_control_facet.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}
fn repo_base(repo: &str) -> String {
    // registered repo -> its path, from the dev.git registry
    // (runtime/dev/repos.json); empty = unknown repo.
    if let Ok(txt) = std::fs::read_to_string("runtime/dev/repos.json") {
        if let Ok(rj) = DataObject::try_from_string(&txt) {
            if let Ok(r) = rj.try_get_object(repo) {
                if r.has("path") { return r.get_string("path"); }
            }
        }
    }
    String::new()
}
fn repo_head(base: &str) -> String {
    // HEAD sha without spawning git: resolve .git/HEAD through the ref
    // file or packed-refs; empty when unresolvable (commit is provenance,
    // hash is the load-bearing field).
    let head = std::fs::read_to_string(format!("{}/.git/HEAD", base)).unwrap_or_default();
    let head = head.trim().to_string();
    if let Some(r) = head.strip_prefix("ref: ") {
        if let Ok(s) = std::fs::read_to_string(format!("{}/.git/{}", base, r)) {
            return s.trim().to_string();
        }
        if let Ok(pk) = std::fs::read_to_string(format!("{}/.git/packed-refs", base)) {
            for line in pk.lines() {
                if line.starts_with('#') || line.starts_with('^') { continue; }
                if let Some((sha, name)) = line.split_once(' ') {
                    if name.trim() == r { return sha.to_string(); }
                }
            }
        }
        return String::new();
    }
    if head.len() == 40 && head.chars().all(|c| c.is_ascii_hexdigit()) { return head; }
    String::new()
}
fn err(msg: String) -> DataObject {
    let mut o = DataObject::new();
    o.put_string("status", "err");
    o.put_string("msg", &msg);
    o
}

let mut entry = entry;

// ── validate the entry shape ────────────────────────────────────────────
if !entry.has("claim") {
    return err("entry.claim is required - one atomic, recallable sentence".to_string());
}
let claim = match entry.try_get_string("claim") {
    Ok(c) => c.trim().to_string(),
    Err(_) => return err("entry.claim must be a string".to_string()),
};
if claim.is_empty() {
    return err("entry.claim must not be empty".to_string());
}
entry.put_string("claim", &claim);
for k in ["detail", "tags", "confidence", "parent"] {
    if entry.has(k) && entry.try_get_string(k).is_err() {
        return err(format!("entry.{} must be a string", k));
    }
}
if entry.has("confidence") {
    let c = entry.get_string("confidence");
    if !["high", "medium", "low"].contains(&c.as_str()) {
        return err(format!("entry.confidence must be high, medium, or low (got '{}')", c));
    }
}
if entry.has("time") {
    if entry.try_get_int("time").is_err() {
        return err("entry.time must be an integer (epoch ms) - omit it to have it stamped".to_string());
    }
} else {
    entry.put_int("time", time());
}

// ── the source pointer: validate, and auto-stamp a facet pointer ────────
let mut stamped = false;
if entry.has("source") {
    let mut src = match entry.try_get_object("source") {
        Ok(s) => s,
        Err(_) => return err("entry.source must be an object ({lib, ctl, facet} or {doc})".to_string()),
    };
    let is_ptr = src.has("lib") && src.has("ctl") && src.has("facet");
    let is_repo = src.has("repo") && src.has("path");
    if !is_ptr && !is_repo && !src.has("doc") {
        return err("entry.source must carry lib+ctl+facet (a store pointer), repo+path (a registered-repo file), or doc".to_string());
    }
    if is_ptr {
        let slib = src.get_string("lib");
        let sctl = src.get_string("ctl");
        let sfacet = src.get_string("facet");
        let sid = lookup_ctl_id(&slib, &sctl);
        let sstore = DataStore::new();
        if !sstore.exists(&slib, &sid) {
            return err(format!("source points at {}.{}, which does not exist", slib, sctl));
        }
        let sdata = sstore.get_data(&slib, &sid).get_object("data");
        if !sdata.has(&sfacet) {
            return err(format!("source points at {}.{} facet '{}', which does not exist", slib, sctl, sfacet));
        }
        if !src.has("hash") || src.get_string("hash").trim().is_empty() {
            let content = sdata.get_string(&sfacet).replace("\r", "");
            src.put_string("hash", &content_hash(&content));
            stamped = true;
        }
        entry.put_object("source", src.clone());
    }
    if is_repo {
        // A registered-repo file pointer: hash the working-tree bytes (the
        // load-bearing staleness field, same FNV as facets) and record HEAD
        // as provenance. Relative paths only - the repo name, not the
        // caller, decides where reads happen.
        let repo = src.get_string("repo");
        let path = src.get_string("path");
        if path.starts_with('/') || path.split('/').any(|s| s == "..") {
            return err("entry.source.path must be relative to the repo root, without '..'".to_string());
        }
        let base = repo_base(&repo);
        if base.is_empty() {
            return err(format!("source repo '{}' is not in the dev.git registry (runtime/dev/repos.json)", repo));
        }
        match std::fs::read_to_string(format!("{}/{}", base, path)) {
            Ok(content) => {
                if !src.has("hash") || src.get_string("hash").trim().is_empty() {
                    src.put_string("hash", &content_hash(&content.replace("\r", "")));
                    stamped = true;
                }
            }
            Err(_) => return err(format!("source points at {}:{}, which does not exist or is not readable", repo, path)),
        }
        if !src.has("commit") || src.get_string("commit").trim().is_empty() {
            let head = repo_head(&base);
            if !head.is_empty() { src.put_string("commit", &head); }
        }
        entry.put_object("source", src.clone());
    }
    if !is_ptr && !is_repo && src.has("doc") {
        // Bind a bare doc pointer when exactly ONE registered repo contains
        // the file: the claim becomes checkable for free. Ambiguity or no
        // match leaves the doc as-is - an unchecked pointer, never a guess.
        let doc = src.get_string("doc");
        if !doc.starts_with('/') && !doc.split('/').any(|s| s == "..") {
            if let Ok(txt) = std::fs::read_to_string("runtime/dev/repos.json") {
                if let Ok(rj) = DataObject::try_from_string(&txt) {
                    let mut found: Vec<(String, String)> = Vec::new();
                    for (name, v) in rj.objects() {
                        if let Data::DObject(r) = v {
                            let ro = DataObject::get(r);
                            if ro.has("path") {
                                let b = ro.get_string("path");
                                if std::path::Path::new(&format!("{}/{}", b, doc)).is_file() {
                                    found.push((name, b));
                                }
                            }
                        }
                    }
                    if found.len() == 1 {
                        let (name, b) = &found[0];
                        src.put_string("repo", name);
                        src.put_string("path", &doc);
                        if let Ok(content) = std::fs::read_to_string(format!("{}/{}", b, doc)) {
                            if !src.has("hash") || src.get_string("hash").trim().is_empty() {
                                src.put_string("hash", &content_hash(&content.replace("\r", "")));
                                stamped = true;
                            }
                        }
                        let head = repo_head(b);
                        if !head.is_empty() && (!src.has("commit") || src.get_string("commit").trim().is_empty()) {
                            src.put_string("commit", &head);
                        }
                        entry.put_object("source", src);
                    }
                }
            }
        }
    }
}

// ── the target domain ───────────────────────────────────────────────────
let ctlid = lookup_ctl_id(&lib, &domain);
// kb.plan is a WORK BOARD, not a memory domain. A plan entry is ACTIONABLE
// WORK-INTENT created by a human or agent.plan.add_item - never a memory
// deposit. The archivist's sweep kept filing session-observations and
// just-fixed-bug reports here (observed live 2026-10-21), polluting the board
// and, via adjudicate, clobbering lifecycle/step_log. Route facts to a
// reference domain or the month bucket.
//
// The gate is INTENT, not the destination (owner, 2026-10): admit only a
// GENUINE TODO - one that came in through the todo front-door and is marked
// `work:true` by agent.plan.add_item. Insights/sweep deposits carry no such
// flag, so they are still refused here. This keeps the archivist from adding
// insights as tasks while un-breaking agent.plan.add_item, which the blunt
// domain check had been rejecting along with the sweep.
let is_plan = lib == "kb" && domain == "plan";
let is_genuine_todo = entry.try_get_boolean("work").unwrap_or(false);
if is_plan && !is_genuine_todo {
    return err("kb.plan is a work board, not a memory domain - file facts into a reference domain (platform-api/workflow/frontend) or the month bucket. New plan items are created by a human or agent.plan.add_item (which marks them work:true), not by memory deposit.".to_string());
}
if is_plan {
    // kb.plan is per-item records now (agent.plan.store), not this
    // control's memory facet: file the todo there.
    return crate::agent::plan::compat::file_new(&entry);
    // Genuine todo admitted. The `work:true` marker is accurate board metadata
    // (this IS a work item) and self-describing, so it rides the entry.
}
let store = DataStore::new();
if !store.exists(&lib, &ctlid) {
    return err(format!("Domain control '{}' not found in library '{}'", domain, lib));
}

// No audience guard (owner's reversal, 2026-08-15): local instances are
// SOVEREIGN. Anyone can edit their copy's code, so anyone can edit their
// copy's beliefs - doctrine tags included - and publish their fork to
// their own peers. Curation happens at the credentialed exits (repo push
// rights, crates.io tokens, the owner's branch-diff review), never by
// policing local writes.

// ── A1: a shipped domain's deposit goes to the overlay, never to the
// committed facet - promote is the only door to shipped bytes ───────────
if shipped(&lib) {
    let record = store.get_data(&lib, &ctlid);
    let data_obj = record.get_object("data");
    let msrc = if data_obj.has("memory") { data_obj.get_string("memory") } else { String::new() };
    let eff = apply_overlay(parse_entries(&msrc), &lib, &domain);
    for i in 0..eff.len() {
        if let Ok(e) = eff.try_get_object(i) {
            if e.has("claim") && e.get_string("claim").trim() == claim {
                return err(format!("an entry with this exact claim already exists in {}.{}", lib, domain));
            }
        }
    }
    let n = eff.len() as i64;
    overlay_append(&lib, &domain, entry);
    let mut o = DataObject::new();
    o.put_string("status", "ok");
    o.put_string("domain", &domain);
    o.put_string("claim", &claim);
    o.put_boolean("stamped", stamped);
    o.put_string("routed", "overlay");
    o.put_int("entries", n + 1);
    return o;
}

let mut record = store.get_data(&lib, &ctlid);
let mut data_obj = record.get_object("data");
let old_source = if data_obj.has("memory") {
    data_obj.get_string("memory").replace("\r", "")
} else {
    String::new()
};
let arr = if old_source.trim().is_empty() {
    DataArray::new()
} else {
    // No DataArray::try_from_string exists - wrap in an object for a clean
    // Result instead of a panic on a malformed facet.
    match DataObject::try_from_string(&format!("{{\"a\":{}}}", old_source)) {
        Ok(w) => match w.try_get_array("a") {
            Ok(a) => a,
            Err(_) => return err(format!("{}.{}'s memory facet is not a JSON ARRAY - fix it before appending", lib, domain)),
        },
        Err(_) => return err(format!("{}.{}'s memory facet is not valid JSON - fix it before appending; it is refused, never clobbered", lib, domain)),
    }
};
let mut arr = arr;
// Exact-claim dedupe (the archivist writes autonomously - a cheap guard
// against the most common duplication; semantic dedupe stays prompt-level).
for i in 0..arr.len() {
    if let Ok(e) = arr.try_get_object(i) {
        if e.has("claim") && e.get_string("claim").trim() == claim {
            return err(format!("an entry with this exact claim already exists in {}.{}", lib, domain));
        }
    }
}
arr.push_object(entry);
let new_source = val(Data::DArray(arr.data_ref), 0) + "\n";

// ── write the facet (attachment key ensured, the patch commands' way) ───
data_obj.put_string("memory", &new_source);
let mut keys = if data_obj.has("attachmentkeynames") {
    data_obj.get_array("attachmentkeynames")
} else {
    DataArray::new()
};
let mut hasit = false;
for i in 0..keys.len() {
    if let Data::DString(s) = keys.get_property(i) {
        if s == "memory" { hasit = true; break; }
    }
}
if !hasit { keys.push_string("memory"); }
data_obj.put_array("attachmentkeynames", keys);
record.put_object("data", data_obj);
record.put_int("time", time());
store.set_data(&lib, &ctlid, record);

// ── journal, the shared _patches shape ──────────────────────────────────
let mut label = format!("memory: {}", claim);
if label.chars().count() > 72 {
    label = label.chars().take(69).collect::<String>() + "...";
}
// Patch history is instance-local and dev.code.patch_journal owns its
// storage: hand it the entry, never touch a journal record directly.
let mut jentry = DataObject::new();
jentry.put_string("author", &author);
jentry.put_string("facet", "memory");
jentry.put_string("cmd", "");
jentry.put_string("old", &old_source);
jentry.put_string("new", &new_source);
jentry.put_string("label", &label);
let mut jargs = DataObject::new();
jargs.put_string("op", "append");
jargs.put_string("lib", &lib);
jargs.put_string("ctl", &ctlid);
jargs.put_string("to_lib", "");
jargs.put_object("entry", jentry);
jargs.put_int("limit", 0);
jargs.put_boolean("dry_run", false);
jargs.put_string("nn_sessionid", "");
let jres = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    flowlang::command::Command::lookup("dev", "code", "patch_journal").execute(jargs)
}));
let patch_id = match jres {
    Ok(Ok(r)) => {
        let r = if r.has("a") { r.get_object("a") } else { r };
        r.try_get_string("patch_id").unwrap_or_default()
    },
    _ => String::new(),
};

let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_string("domain", &domain);
o.put_string("claim", &claim);
o.put_boolean("stamped", stamped);
o.put_int("entries", arr.len() as i64);
o.put_string("patch_id", &patch_id);
o
}
