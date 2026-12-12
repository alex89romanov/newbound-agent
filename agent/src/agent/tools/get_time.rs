use ndata::dataobject::DataObject;
use flowlang::flowlang::system::time::time;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &[], || {
        get_time()
    })
}

pub fn get_time() -> i64 {
time()
}
