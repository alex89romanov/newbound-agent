use flowlang::flowlang::file::exists::exists;
use flowlang::flowlang::file::is_dir::is_dir;
use flowlang::flowlang::file::mime_type::mime_type;
use ndata::dataobject::DataObject;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        get_path_info(arg_0)
    })
}

pub fn get_path_info(path: String) -> DataObject {
let e = exists(path.clone());
let d = e && is_dir(path.clone());
let mut o = DataObject::new();
o.put_boolean("exists", e);
o.put_boolean("is_dir", d);
o.put_string("mime_type", &(if e && !d { mime_type(path) } else { String::new() }));
o
}
