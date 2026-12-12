use ndata::dataobject::DataObject;
use std::process::Command;
pub fn execute(o: DataObject) -> DataObject {
    ::flowlang::rustcmd::guard(&o, &["host", "cmd", "timeout_secs"], || {
        let arg_0: String = o.get_string("host");
        let arg_1: String = o.get_string("cmd");
        let arg_2: i64 = o.get_int("timeout_secs");
        ssh_run(arg_0, arg_1, arg_2)
    })
}

pub fn ssh_run(host: String, cmd: String, timeout_secs: i64) -> DataObject {
let to = if timeout_secs <= 0 { 10 } else { timeout_secs };
let result = Command::new("ssh")
  .arg("-o").arg("BatchMode=yes")
  .arg("-o").arg("StrictHostKeyChecking=accept-new")
  .arg("-o").arg(format!("ConnectTimeout={}", to))
  .arg(&host)
  .arg(&cmd)
  .output();
let mut out = DataObject::new();
match result {
  Ok(r) => {
    out.put_boolean("ok", r.status.success());
    out.put_int("exit_code", r.status.code().unwrap_or(-1) as i64);
    out.put_string("stdout", &String::from_utf8_lossy(&r.stdout));
    out.put_string("stderr", &String::from_utf8_lossy(&r.stderr));
  },
  Err(e) => {
    out.put_boolean("ok", false);
    out.put_int("exit_code", -1);
    out.put_string("stdout", "");
    out.put_string("stderr", &format!("failed to spawn ssh: {}", e));
  }
}
out
}
