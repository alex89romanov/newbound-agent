let mut b = match owned_build(&build, &nn_sessionid) { Ok(b) => b, Err(e) => return reply_err(&e) };
let tool = tool.trim().to_string();
let args = match args {
    Data::DObject(_) => args.object(),
    Data::DString(s) if s.trim().is_empty() => DataObject::new(),
    Data::DString(s) => match DataObject::try_from_string(&s) { Ok(o) => o, Err(_) => return reply_err("args must be a JSON object.") },
    Data::DNull => DataObject::new(),
    _ => return reply_err("args must be a JSON object."),
};
if let Err(e) = gate(&tool, &b) {
    log_call(&mut b, &tool, "refused by policy", false);
    let _ = save_build(&b);
    return reply_err(&e);
}
let target = match tool.as_str() {
    "read_doc" => str_arg_pub(&args, "url"),
    "write_command" | "read_command" => str_arg_pub(&args, "cmd"),
    _ => String::new(),
};
let result: Result<DataObject, String> = match tool.as_str() {
    "check_mcp" => tool_check_mcp(&mut b, &args).map(|t| reply_tool(true, &t)),
    "read_doc" => tool_read_doc(&mut b, &args).map(|t| reply_tool(true, &t)),
    "propose_plan" => tool_propose_plan(&mut b, &args).map(|(t, p)| { let mut o = reply_tool(true, &t); o.put_object("plan", p); o }),
    "create_library" => tool_create_library(&mut b, &nn_sessionid).map(|t| reply_tool(true, &t)),
    "write_command" => tool_write_command(&mut b, &args, &nn_sessionid).map(|(ok, t)| reply_tool(ok, &t)),
    "read_command" => tool_read_command(&b, &args).map(|t| reply_tool(true, &t)),
    "run_test" => tool_run_test(&mut b).map(|(ok, t)| reply_tool(ok, &t)),
    "write_readme" => tool_write_readme(&mut b, &args).map(|t| reply_tool(true, &t)),
    "finish" => tool_finish(&mut b, &args, &nn_sessionid).map(|r| {
        let mut o = reply_tool(true, &format!("Finished and committed. Now report to the person. Facts: {}", r.to_string()));
        o.put_object("report", r); o }),
    _ => Err("unknown tool".to_string()),
};
match result {
    Ok(o) => {
        log_call(&mut b, &tool, &target, o.try_get_boolean("ok").unwrap_or(true));
        if let Err(e) = save_build(&b) { return reply_err(&e); }
        o
    }
    Err(e) => {
        log_call(&mut b, &tool, &target, false);
        let _ = save_build(&b);
        reply_err(&e)
    }
}
