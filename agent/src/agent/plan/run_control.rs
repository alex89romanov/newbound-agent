use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use flowlang::datastore::DataStore;
use flowlang::flowlang::system::time::time;
pub fn execute(o: DataObject) -> DataObject {
    use std::panic;
    for p in ["run_id", "claim", "action", "note", "base", "nn_sessionid"] {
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
        let arg_0: String = o.get_string("run_id");
        let arg_1: String = o.get_string("claim");
        let arg_2: String = o.get_string("action");
        let arg_3: String = o.get_string("note");
        let arg_4: String = o.get_string("base");
        let arg_5: String = o.get_string("nn_sessionid");
        run_control(arg_0, arg_1, arg_2, arg_3, arg_4, arg_5)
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

pub fn run_control(run_id: String, claim: String, action: String, note: String, base: String, nn_sessionid: String) -> DataObject {
fn sid_for_note(sid: &str) -> String { sid.to_string() }
// Run-scoped control record. pause/stop take effect at a real model/tool
// boundary; resume is a normal accepted/in-progress step, never an
// authorization bypass. No thread/process is killed and no raw prompt is stored.
let action = action.trim().to_lowercase();
if !["pause", "stop", "resume", "clear"].contains(&action.as_str()) {
    let mut o=DataObject::new(); o.put_string("status","err"); o.put_string("msg","action must be pause, stop, resume, or clear"); return o;
}
if run_id.len()>160 || note.chars().count()>8000 {
    let mut o=DataObject::new(); o.put_string("status","err"); o.put_string("msg","run_id or note exceeds its bound"); return o;
}
let mut claim = claim;
let mut item_checkpoint=DataObject::new();
let mut last_run=String::new();
let mut active_run=String::new();
let mut lifecycle=String::new();
let b=crate::api::agent::plan::board();
for x in b.get_array("entries").objects() {
    let e=x.object();
    if e.try_get_string("claim").unwrap_or_default()==claim {
        lifecycle=e.try_get_string("tags").unwrap_or_default();
        item_checkpoint=e.try_get_object("checkpoint").unwrap_or_else(|_|DataObject::new());
        last_run=e.try_get_object("last_run").ok().and_then(|r|r.try_get_string("run_id").ok()).unwrap_or_default();
        active_run=e.try_get_object("active_run").ok().and_then(|r|r.try_get_string("run_id").ok()).unwrap_or_default();
    }
}
let store=DataStore::new();
let mut run=DataObject::new();
if store.exists("runtime","agent_plan_runs") {
    let runs=store.get_data("runtime","agent_plan_runs").get_object("data").get_array("runs");
    for i in 0..runs.len(){let r=runs.get_object(i);if r.try_get_string("run_id").unwrap_or_default()==run_id {run=r;break;}}
}
if claim.is_empty(){claim=run.try_get_string("claim").unwrap_or_default();}
if claim.is_empty(){
    let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","run has no plan-item claim");return o;
}
if lifecycle.is_empty(){
    // Resolve the claim after recovering it from the run.
    for x in b.get_array("entries").objects(){let e=x.object();if e.try_get_string("claim").unwrap_or_default()==claim{
        lifecycle=e.try_get_string("tags").unwrap_or_default();
        item_checkpoint=e.try_get_object("checkpoint").unwrap_or_else(|_|DataObject::new());
        last_run=e.try_get_object("last_run").ok().and_then(|r|r.try_get_string("run_id").ok()).unwrap_or_default();
        active_run=e.try_get_object("active_run").ok().and_then(|r|r.try_get_string("run_id").ok()).unwrap_or_default();
    }}
}
if lifecycle.is_empty(){let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","plan item not found");return o;}
let live = run.try_get_boolean("active").unwrap_or(false);
let requested_now = run.try_get_object("control").ok().and_then(|c|c.try_get_string("requested").ok()).unwrap_or_default();
let requested_pending = run.try_get_object("control").ok().and_then(|c|c.try_get_string("state").ok()).unwrap_or_default()=="requested";
let live = run.try_get_boolean("active").unwrap_or(false) || (run.try_get_string("outcome").unwrap_or_default()!="STOPPED" && requested_pending && (requested_now=="pause" || requested_now=="stop"));
if (action=="pause"||action=="stop") && !live {
    let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","run is not active; its checkpoint is already available for resume");return o;
}
if action=="resume" && !lifecycle.split(',').any(|t|{let t=t.trim();t=="accepted"||t=="in-progress"}) {
    let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","item is not accepted/in-progress; re-accept it through the normal lifecycle gate before resuming");return o;
}
if action=="resume" && run.try_get_boolean("active").unwrap_or(false) {
    let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","run is still active; pause or stop it before starting a new turn");return o;
}
if action=="resume" && (run_id.is_empty() || (run_id!=last_run && run_id!=active_run && run_id!=item_checkpoint.try_get_string("run_id").unwrap_or_default())) {
    let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","resume requires the item's current or last run; choose its saved checkpoint rather than an unrelated history entry");return o;
}
if action=="resume" && !note.trim().is_empty() {
    let nr=crate::api::agent::plan::add_note(claim.clone(),note.clone(),nn_sessionid.clone());
    if nr.try_get_string("status").unwrap_or_default()!="ok" {let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg", &format!("could not journal resume guidance: {}",nr.try_get_string("msg").unwrap_or_default()));return o;}
}
if action=="resume" {
    let prior_control = run.try_get_object("control").unwrap_or_else(|_|DataObject::new());
    let resume_note = if !note.trim().is_empty() {note.clone()} else if !prior_control.try_get_string("note").unwrap_or_default().is_empty() {prior_control.try_get_string("note").unwrap_or_default()} else {item_checkpoint.try_get_string("guidance").unwrap_or_default()};
    let resume_rid = run_id.clone();
    let resume_claim = claim.clone();
    let _guard=crate::agent::plan::run_state::lock();
    if store.exists("runtime","agent_plan_runs") {
        let mut rec=store.get_data("runtime","agent_plan_runs");let mut d=rec.get_object("data");let runs=d.get_array("runs");
        for i in 0..runs.len(){let mut r=runs.get_object(i);if r.try_get_string("run_id").unwrap_or_default()==run_id {
            r.put_boolean("paused",false);r.put_boolean("stop_requested",false);r.remove_property("control");r.put_string("control_state","resuming");
        }}
        d.put_array("runs",runs);rec.put_object("data",d);store.set_data("runtime","agent_plan_runs",rec);
    }
    drop(_guard);
    let h=crate::api::agent::plan::board_hash().get_string("hash");
    let fresh=crate::api::agent::plan::board();
    for x in fresh.get_array("entries").objects(){let e=x.object();if e.try_get_string("claim").unwrap_or_default()!=claim{continue;}
        if e.has("control") {
            let lifecycle=e.try_get_string("tags").unwrap_or_default();
            let to=if lifecycle.split(',').any(|t|t.trim()=="accepted"){"accepted"}else{"in-progress"};
            let mr=crate::api::agent::plan::move_item(claim.clone(),to.to_string(),h.clone(),nn_sessionid.clone());
            if mr.try_get_string("status").unwrap_or_default()!="ok" {return mr;}
        }
    }
    if !resume_note.trim().is_empty() && note.trim().is_empty() {
        let nr=crate::api::agent::plan::add_note(resume_claim.clone(),format!("Resume guidance from the previous run:\n{}",resume_note),sid_for_note(&nn_sessionid));
        if nr.try_get_string("status").unwrap_or_default()!="ok" {let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","could not carry pause guidance into the resumed turn");return o;}
    }
    // HAND OFF TO THE WORKER (2026-11): when plan autonomy is armed and the
    // worker is alive, resume does NOT run the turn on this request thread -
    // that turn was invisible to the worker, which kept stepping (often the
    // same item, un-parked by the resume note) and two runs alternated. Clear
    // the hold (done above), stamp a `resume` receipt (it changes the
    // worker's park fingerprint, un-parking the item), and return at once;
    // the worker steps it through the normal gate. With autonomy off the
    // turn runs here as before - step_item's plan step lock now refuses any
    // overlap with `busy`.
    let ws = crate::api::agent::plan::worker_status();
    if ws.try_get_boolean("plan_autonomy").unwrap_or(false) && ws.try_get_boolean("alive").unwrap_or(false) {
        let cap = ws.try_get_int("max_steps").unwrap_or(20);
        let b2 = crate::api::agent::plan::board();
        let arr = b2.get_array("entries");
        for i in 0..arr.len() {
            let mut e = match arr.try_get_object(i) { Ok(e) => e, Err(_) => continue };
            if e.try_get_string("claim").unwrap_or_default() != resume_claim { continue; }
            let steps = e.try_get_array("step_log").map(|a| a.len() as i64).unwrap_or(0);
            if steps >= cap {
                let mut o = DataObject::new(); o.put_string("status", "err"); o.put_string("action", "needs_reapproval");
                o.put_string("msg", "convergence guard: this item has used its MAX_PLAN_STEPS - re-accept it (move to accepted) to authorize more turns");
                return o;
            }
            let mut receipt = DataObject::new(); receipt.put_string("run_id", &resume_rid); receipt.put_string("note", &resume_note);
            receipt.put_int("time", flowlang::flowlang::system::time::time()); receipt.put_string("state", "queued");
            e.put_object("resume", receipt);
            let w = crate::agent::plan::compat::facet_write("kb".to_string(), "plan".to_string(), "memory".to_string(), "".to_string(),
                arr.to_string(), b2.get_string("hash"), "plan resume queued for the plan worker".to_string(), "plan-board".to_string(), nn_sessionid.clone());
            let wok = w.try_get_boolean("ok").unwrap_or(false) || w.try_get_string("status").map(|s| s == "ok").unwrap_or(false);
            let mut o = DataObject::new();
            if !wok {
                o.put_string("status", "err");
                o.put_string("msg", "the hold was cleared but the resume receipt could not be written (the board changed) - press resume again");
                return o;
            }
            o.put_string("status", "ok"); o.put_string("action", "queued"); o.put_string("claim", &resume_claim);
            o.put_string("msg", "Resume queued: the plan worker runs this item's next turn through the normal gate (one plan step at a time).");
            return o;
        }
        let mut o = DataObject::new(); o.put_string("status", "err"); o.put_string("msg", "plan item vanished from the board"); return o;
    }
    let h=crate::api::agent::plan::board_hash().get_string("hash");
    let sid=nn_sessionid.clone();
    let r=crate::api::agent::plan::step_item(claim,h,nn_sessionid);
    let resume_ok = r.try_get_string("status").unwrap_or_default()=="ok" && !["gated","start_failed","needs_reapproval","defer_stale"].contains(&r.try_get_string("action").unwrap_or_default().as_str());
    // Preserve WHY work resumed, not just the fact that another turn ran.
    let b2=crate::api::agent::plan::board();
    let mut arr=b2.get_array("entries");
    for i in 0..arr.len(){let mut e=arr.get_object(i);if e.try_get_string("claim").unwrap_or_default()!=resume_claim{continue;}
        let mut receipt=DataObject::new();receipt.put_string("run_id",&resume_rid);receipt.put_string("note",&resume_note);
        receipt.put_int("time",flowlang::flowlang::system::time::time());receipt.put_string("state",if resume_ok{"resumed"}else{"resume_failed"});e.put_object("resume",receipt);
        let _=crate::agent::plan::compat::facet_write("kb".to_string(),"plan".to_string(),"memory".to_string(),"".to_string(),arr.to_string(),b2.get_string("hash"),"plan resumed with guidance".to_string(),"plan-board".to_string(),sid);
        break;
    }
    return r;
}
if action=="clear" {
    if run.try_get_boolean("active").unwrap_or(false) && run.try_get_int("ended").unwrap_or(0)==0 {
        let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","cannot clear control on a live run; use pause or stop at a safe boundary");return o;
    }
    let _guard=crate::agent::plan::run_state::lock();
    if store.exists("runtime","agent_plan_runs") {
        let mut rec=store.get_data("runtime","agent_plan_runs");let mut d=rec.get_object("data");let runs=d.get_array("runs");
        for i in 0..runs.len(){let mut r=runs.get_object(i);if r.try_get_string("run_id").unwrap_or_default()==run_id{r.remove_property("control");r.put_string("control_state","cleared");}}
        d.put_array("runs",runs);rec.put_object("data",d);store.set_data("runtime","agent_plan_runs",rec);
    }
    drop(_guard);
    // Clearing is a runtime control operation only; it must not rewrite the
    // whole board or create a misleading plan-item journal entry.
    let mut o=DataObject::new();o.put_string("status","ok");o.put_string("action","clear");return o;
}
// Pause and stop write the request under the runtime lock, so concurrent
// activity updates cannot erase it. tool_loop observes this at boundaries.
let control=DataObject::new();
{
    let _guard=crate::agent::plan::run_state::lock();
    let store=DataStore::new();
    let mut rec=if store.exists("runtime","agent_plan_runs"){store.get_data("runtime","agent_plan_runs")}else{
        let mut r=DataObject::new();r.put_string("id","agent_plan_runs");r.put_string("username","system");r.put_array("readers",DataArray::new());r.put_array("writers",DataArray::new());r.put_object("data",{let mut d=DataObject::new();d.put_array("runs",DataArray::new());d});r
    };
    let mut d=rec.get_object("data");let runs=d.get_array("runs");let mut found=false;
    for i in 0..runs.len(){let mut r=runs.get_object(i);if r.try_get_string("run_id").unwrap_or_default()!=run_id{continue;}found=true;
        let mut c=DataObject::new();c.put_string("requested", &action);c.put_int("time",time());c.put_string("note", &note);
        c.put_string("state","requested");r.put_object("control",c);r.put_string("control_state","requested");r.put_string("control_note",&note);
        r.put_boolean("paused", action=="pause"); r.put_boolean("stop_requested", action=="stop");
        if action=="pause"{r.put_string("state","pause requested");}else{r.put_string("state","stop requested");}
    }
    if !found {let mut o=DataObject::new();o.put_string("status","err");o.put_string("msg","active run record not found");return o;}
    d.put_array("runs",runs);rec.put_object("data",d);store.set_data("runtime","agent_plan_runs",rec);
}
let mut out=DataObject::new();out.put_string("status","ok");out.put_string("action",&action);out.put_string("run_id",&run_id);out.put_string("claim",&claim);
out.put_string("boundary","The current model/tool boundary will finish; no new model round will begin after the request is observed.");out
}
