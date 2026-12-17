use ndata::dataobject::DataObject;
use ndata::data::Data;
use crate::agent::connectors::tools::*;

pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["build", "decision", "plan", "nn_sessionid"], || {
        let arg_0: String = o.get_string("build");
        let arg_1: String = o.get_string("decision");
        let arg_2: Data = o.get_property("plan");
        let arg_3: String = o.get_string("nn_sessionid");
        confirm_plan(arg_0, arg_1, arg_2, arg_3)
    })
}

pub fn confirm_plan(build: String, decision: String, plan: Data, nn_sessionid: String) -> DataObject {
let mut b = match owned_build(&build, &nn_sessionid) { Ok(b) => b, Err(e) => return reply_err(&e) };
if b.try_get_boolean("finished").unwrap_or(false) { return reply_err("This build is finished."); }
if b.try_get_boolean("library_created").unwrap_or(false) { return reply_err("The plan is fixed once the library exists."); }
let note;
match decision.trim() {
    "confirm" => {
        let chosen = match plan {
            Data::DObject(_) => match check_plan(&plan.object(), &hashes_of(&b)) { Ok(p) => p, Err(e) => return reply_err(&e) },
            _ => match b.try_get_object("proposed_plan") { Ok(p) => p, Err(_) => return reply_err("There's no plan to confirm yet.") },
        };
        let names = plan_action_names(&chosen).join(", ");
        note = if let Data::DObject(_) = plan {
            format!("The person edited and confirmed the plan. Build exactly these actions: {}. Go ahead: create_library, then the commands.", names)
        } else {
            format!("The person confirmed the plan ({}). Go ahead: create_library, then the commands.", names)
        };
        b.put_object("plan", chosen);
        b.put_boolean("plan_confirmed", true);
    }
    "decline" => {
        b.remove_property("proposed_plan");
        b.put_boolean("plan_confirmed", false);
        note = "The person declined the plan. Ask them what to change; don't write anything.".to_string();
    }
    _ => return reply_err("decision is confirm or decline."),
}
log_call(&mut b, "confirm_plan", decision.trim(), true);
if let Err(e) = save_build(&b) { return reply_err(&e); }
let mut o = DataObject::new();
o.put_string("status", "ok");
o.put_boolean("plan_confirmed", b.try_get_boolean("plan_confirmed").unwrap_or(false));
o.put_string("note", &note);
o

}
