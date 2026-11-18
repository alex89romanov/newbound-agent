use ndata::dataobject::DataObject;
use ndata::data::Data;
use crate::agent::connectors::tools::*;

pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["build", "hashes", "nn_sessionid"] {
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
        let arg_1: Data = o.get_property("hashes");
        let arg_2: String = o.get_string("nn_sessionid");
        note_typed(arg_0, arg_1, arg_2)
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

pub fn note_typed(build: String, hashes: Data, nn_sessionid: String) -> DataObject {
let mut b = match owned_build(&build, &nn_sessionid) { Ok(b) => b, Err(e) => return reply_err(&e) };
let mut hs: Vec<String> = Vec::new();
if let Data::DArray(_) = hashes {
    for x in hashes.array().objects() { if let Data::DString(s) = x { hs.push(s.trim().to_ascii_lowercase()); } }
} else { return reply_err("hashes is a list of SHA-256 hex strings."); }
add_hashes(&mut b, &hs);
if let Err(e) = save_build(&b) { return reply_err(&e); }
let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_int("count", hashes_of(&b).len() as i64);
o

}
