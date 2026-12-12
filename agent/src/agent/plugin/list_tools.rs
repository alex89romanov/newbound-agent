use ndata::dataobject::DataObject;

pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &[], || {
        list_tools()
    })
}

pub fn list_tools() -> DataObject {
flowlang::mcp::mcp::list_tools::list_tools()
}
