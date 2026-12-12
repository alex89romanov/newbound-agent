use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["path", "data"], || {
        let arg_0: String = o.get_string("path");
        let arg_1: DataObject = o.get_object("data");
        write_properties(arg_0, arg_1)
    })
}

pub fn write_properties(path: String, data: DataObject) -> String {
flowlang::flowlang::file::write_properties::write_properties(path, data)
}
