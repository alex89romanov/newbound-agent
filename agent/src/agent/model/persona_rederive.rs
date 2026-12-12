use ndata::dataobject::DataObject;
use flowlang::datastore::DataStore;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &[], || {
        persona_rederive()
    })
}

pub fn persona_rederive() -> DataObject {
// persona_rederive: POST /persona_rederive - derive (or re-derive)
// the personality adapter from persona/persona.jsonl against the user
// pointer's CURRENT base (Phase 8b). Blocks through the training run
// and returns the full derivation report; the gate (held-out persona
// gain + standard-loss guard) can reject it, which leaves the serving
// pointer untouched. The probe normally triggers this on its own -
// this command is the deliberate manual version.
fn prop(key: &str, dflt: &str) -> String {
    (|| -> Option<String> {
        let s = DataStore::globals().try_get_object("system").ok()?;
        let a = s.try_get_object("apps").ok()?;
        let g = a.try_get_object("agent").ok()?;
        let r = g.try_get_object("runtime").ok()?;
        match r.try_get_string(key) {
            Ok(v) if !v.trim().is_empty() => Some(v.trim().to_string()),
            _ => None,
        }
    })().unwrap_or_else(|| dflt.to_string())
}
fn err(msg: String) -> DataObject {
    let mut o = DataObject::new();
    o.put_string("status", "err");
    o.put_string("msg", &msg);
    o
}

let url = format!("http://127.0.0.1:{}/persona_rederive", prop("MODEL_SERVICE_PORT", "8077"));
let resp = ureq::AgentBuilder::new()
    .timeout(std::time::Duration::from_millis(1800000))
    .build()
    .post(&url)
    .set("Content-Type", "application/json")
    .send_string("{}");
match resp {
    Ok(r) => match r.into_string() {
        Ok(t) => match DataObject::try_from_string(&t) {
            Ok(d) => d,
            Err(_) => err(format!("service answered non-JSON at {}", url)),
        },
        Err(e) => err(format!("service read failed: {}", e)),
    },
    Err(ureq::Error::Status(_code, r)) => match r.into_string() {
        Ok(t) => match DataObject::try_from_string(&t) {
            Ok(d) => d,
            Err(_) => err("derivation refused".to_string()),
        },
        Err(e) => err(format!("service read failed: {}", e)),
    },
    Err(e) => err(format!("model service unreachable at {}: {}", url, e)),
}

}
