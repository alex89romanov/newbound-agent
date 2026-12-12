use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["path"], || {
        let arg_0: String = o.get_string("path");
        read_properties(arg_0)
    })
}

pub fn read_properties(path: String) -> DataObject {
flowlang::flowlang::file::read_properties::read_properties(path)
}
