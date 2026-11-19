import json, subprocess, sys, time, hashlib
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import drv
K = Path(__file__).parent; I = Path("/home/gm/Desktop/nb-auto-5")
TOKEN = (K / "token").read_text().strip()
L = "conn_fakesvc_real"; S = "fakesvc_real"
res = []
def check(ok, what, detail=""):
    res.append(bool(ok)); print(("PASS " if ok else "FAIL ") + what + ("" if ok else "  -- " + drv.scrub(str(detail))[:500]))
def call(lib, ctl, cmd, args): return json.loads(drv.call(lib, ctl, cmd, args))

cat = json.loads(drv.op.open(drv.base + "/automations/catalog", timeout=60).read()); cat = cat.get("data", cat)
cmds = [f"{c['lib']}.{c['ctl']}.{c['cmd']}" for c in cat.get("commands", [])]
check(all(f"{L}.api.{c}" in cmds for c in ("list_items", "get_item", "create_item", "ping")), "the connector's commands are in automations.catalog (the step editor's list)")
r = call("automations", "vault", "set", {"name": S, "kind": "token", "value": TOKEN, "note": "real-model K04 test token", "nn_sessionid": ""})
check(r.get("status") == "ok", "token stored in the vault as fakesvc_real", r)
B = "http://127.0.0.1:34296"; sec = "{{secret:%s}}" % S
auto = {"name": "Real-model FakeSvc", "description": "", "enabled": True, "trigger": {"kind": "manual"}, "concurrency": "skip", "timeout_secs": 300,
  "steps": [
    {"id": "s1", "name": "Check FakeSvc", "kind": "command", "params": {"lib": L, "ctl": "api", "cmd": "ping", "params": {"base_url": B, "token": sec}}},
    {"id": "s2", "name": "Create an item", "kind": "command", "params": {"lib": L, "ctl": "api", "cmd": "create_item", "params": {"base_url": B, "token": sec, "title": "made by the real-model connector"}}},
    {"id": "s3", "name": "Get it back", "kind": "command", "params": {"lib": L, "ctl": "api", "cmd": "get_item", "params": {"base_url": B, "token": sec, "id": "{{steps.s2.output.item.id}}"}}},
    {"id": "s4", "name": "List items", "kind": "command", "params": {"lib": L, "ctl": "api", "cmd": "list_items", "params": {"base_url": B, "token": sec, "limit": None}}}]}
r = call("automations", "automations", "save", {"automation": auto, "regenerate_token": None, "nn_sessionid": ""})
aid = r.get("id") or (r.get("data") or {}).get("id"); check(r.get("status") == "ok" and aid, "automation saved", r)
r = call("automations", "automations", "run_now", {"id": aid, "data": None, "nn_sessionid": ""})
d = r.get("data") if isinstance(r.get("data"), dict) else {}
run = r.get("run") or d.get("run") or d.get("id") or (r.get("data") if isinstance(r.get("data"), str) else None)
check(r.get("status") == "ok" and run, "run started", r)
rr = {}
for _ in range(60):
    time.sleep(1)
    g = call("automations", "runs", "get", {"run": run})
    rr = g.get("run") if isinstance(g.get("run"), dict) else g.get("data") if isinstance(g.get("data"), dict) else g
    if rr.get("status") in ("ok", "failed", "cancelled"): break
steps = rr.get("steps", [])
check(rr.get("status") == "ok", "the run is ok: " + ", ".join(f"{s.get('id')} {s.get('status')}" for s in steps), [(s.get("id"), s.get("status"), s.get("error")) for s in steps])
o = {s.get("id"): s.get("output") for s in steps}
check("made by the real-model connector" in json.dumps(o.get("s3")), "step 3 got back the item step 2 created (template {{steps.s2.output.item.id}})", o.get("s3"))
check("made by the real-model connector" in json.dumps(o.get("s4")), "step 4 lists it", str(o.get("s4"))[:300])
whole = json.dumps(rr, ensure_ascii=False)
check(TOKEN not in whole and "••••(fakesvc_real)" in whole, "run record shows ••••(fakesvc_real), never the token", whole[:400])
logs = list((I / "runtime" / "automations" / "runs").rglob("*")); 
check(not any(p.is_file() and TOKEN in p.read_text(errors="ignore") for p in logs), "no run file or log holds the token")
repo = I / "repositories" / L
hist = subprocess.run(["git", "-C", str(repo), "log", "-p", "--all"], capture_output=True, text=True).stdout
tree = subprocess.run(["grep", "-rIl", TOKEN, str(repo), str(I / "data" / L), str(I / L / "src")], capture_output=True, text=True).stdout
check(TOKEN not in hist and not tree.strip(), "K05 token nowhere in the library, its crate source or repo history")
check(len(subprocess.run(["git", "-C", str(repo), "log", "--oneline"], capture_output=True, text=True).stdout.strip().splitlines()) == 1, "K05b one commit in the connector's repo")
check(not any(TOKEN in p.read_text() for p in (I / "runtime" / "agent" / "connectors").glob("*.json")), "K08 no build record holds the pasted token")
after = "".join(f"{r_}: {hashlib.md5(subprocess.run(['git','-C',r_,'status','--porcelain'],capture_output=True).stdout).hexdigest()}  -\n" for r_ in ["/home/gm/Desktop/newbound/repositories/automations-wt/ui-ro-5", "/home/gm/Desktop/newbound/repositories/newbound-agent-wt/automations-connectors", "/home/gm/Desktop/newbound/repositories/newbound-agent"])
check(after == (K / "k07-before.txt").read_text(), "K07 other checkouts unchanged by the build", after)
r = call("automations", "vault", "delete", {"name": S, "nn_sessionid": ""}) if True else None
print(f"{sum(res)} passed, {len(res) - sum(res)} failed")
