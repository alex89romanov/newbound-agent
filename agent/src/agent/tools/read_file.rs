use ndata::dataobject::DataObject;
use flowlang::flowlang::file::read_all_string::read_all_string;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        read_file(arg_0)
    })
}

pub fn read_file(path: String) -> String {
read_all_string(path)
}
