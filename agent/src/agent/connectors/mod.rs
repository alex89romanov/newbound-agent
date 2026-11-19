// This file is auto-generated and managed by the flowlang build script.
use flowlang::rustcmd::Transform;
pub mod list;
pub mod call;
pub mod confirm_plan;
pub mod note_typed;
pub mod start;
pub mod test_policy;
pub mod tools;
pub fn cmdinit(cmds: &mut Vec<(String, Transform, String)>) {
    cmds.push(("knxutv1a1f0d31e4eoa".to_string(), tools::execute, "".to_string()));
    cmds.push(("goupos1a1f0d47c0fx10".to_string(), test_policy::execute, "".to_string()));
    cmds.push(("ihwwrl1a1f0d6d88es19".to_string(), start::execute, "".to_string()));
    cmds.push(("zusxor1a1f0d7130ei1e".to_string(), note_typed::execute, "".to_string()));
    cmds.push(("pwpgsh1a1f0d74d0ew23".to_string(), confirm_plan::execute, "".to_string()));
    cmds.push(("yotglz1a1f0d9014el28".to_string(), call::execute, "".to_string()));
    cmds.push(("hojmwi1a1f10b440ey2".to_string(), list::execute, "".to_string()));
}
