use ndata::dataobject::DataObject;
use ndata::dataarray::DataArray;
use flowlang::flowlang::file::list::list;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        list_dir(arg_0)
    })
}

pub fn list_dir(path: String) -> DataArray {
list(path)
}
