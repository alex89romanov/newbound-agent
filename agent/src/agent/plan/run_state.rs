use ndata::dataobject::DataObject;
use std::sync::{Mutex, MutexGuard, OnceLock};
use flowlang::datastore::DataStore;

pub fn lock() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn control(run_id: &str) -> DataObject {
    let store = DataStore::new();
    if !store.exists("runtime", "agent_plan_runs") { return DataObject::new(); }
    let runs = store.get_data("runtime", "agent_plan_runs").get_object("data").get_array("runs");
    for i in 0..runs.len() {
        let r = runs.get_object(i);
        if r.try_get_string("run_id").unwrap_or_default() == run_id {
            return r.try_get_object("control").unwrap_or_else(|_| DataObject::new());
        }
    }
    DataObject::new()
}
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &[], || {
        run_state()
    })
}

pub fn run_state() -> DataObject {
// Internal shared lock facet. The meaningful API is run_state::lock(), used
// by activity_emit and run_control around runtime read/modify/write cycles.
let mut out = DataObject::new();
out.put_string("status", "ok");
out.put_string("scope", "runtime.agent_plan_runs transaction lock");
out
}
