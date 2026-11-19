#!/usr/bin/env python3
"""K04 tail, K05, K07: after the dialog built conn_fakesvc, store the FakeSvc
token in the vault, save an automation whose command step passes
{{secret:fakesvc}}, run it, and check the run; then grep for the token and
compare the other repos' git status. Prints no secret."""
import json, subprocess, sys, time
from pathlib import Path

K = Path(__file__).resolve().parent   # token.txt and k07-before.txt live here while the K-tests run
I = "/home/gm/Desktop/nb-auto-5"
NB = ["python3", "/home/gm/Desktop/newbound/repositories/automations-wt/int-ro-5/tools/nb.py", I]
TOKEN = (K / "token.txt").read_text().strip()


sys.path.insert(0, str(K.parent.parent.parent / "tools" / "smoke"))
from connectors import Inst   # tools/smoke/connectors.py
INST = Inst(I)
def call(lib, ctl, cmd, args):
    t0 = time.time()
    r = INST.call(lib, ctl, cmd, args)
    print(f"  {lib}.{ctl}.{cmd} {time.time() - t0:.1f}s", flush=True)
    return r


res = []
def check(ok, what, detail=""):
    ok = bool(ok)
    res.append(ok)
    print(("PASS " if ok else "FAIL ") + what + ("" if ok else "  -- " + str(detail).replace(TOKEN, "<TOKEN>")[:400]))


cat = json.loads(INST.get("/automations/catalog"))
cat = cat.get("data", cat)
cmds = [f"{c['lib']}.{c['ctl']}.{c['cmd']}" for c in cat.get("commands", [])]
check("conn_fakesvc.api.list_items" in cmds and "conn_fakesvc.api.create_item" in cmds, "K04a the connector's commands are in automations.catalog")

for a in (call("automations", "automations", "list", {}).get("data") or []):
    if a.get("name") == "K04 FakeSvc":
        call("automations", "automations", "delete", {"id": a["id"], "delete_runs": True})
r = call("automations", "vault", "set", {"name": "fakesvc", "kind": "token", "value": TOKEN, "note": "K04 test token", "nn_sessionid": ""})
check(r.get("status") == "ok", "K04b token stored in the vault as fakesvc", r)

auto = {"name": "K04 FakeSvc", "description": "", "enabled": True, "trigger": {"kind": "manual"}, "concurrency": "skip", "timeout_secs": 300,
        "steps": [{"id": "s1", "name": "Create an item", "kind": "command", "params": {"lib": "conn_fakesvc", "ctl": "api", "cmd": "create_item",
                   "params": {"base_url": "http://127.0.0.1:34296", "token": "{{secret:fakesvc}}", "title": "from automation"}}},
                  {"id": "s2", "name": "List items", "kind": "command", "params": {"lib": "conn_fakesvc", "ctl": "api", "cmd": "list_items",
                   "params": {"base_url": "http://127.0.0.1:34296", "token": "{{secret:fakesvc}}", "limit": None}}}]}
r = call("automations", "automations", "save", {"automation": auto, "regenerate_token": None, "nn_sessionid": ""})
aid = r.get("id") or (r.get("data") or {}).get("id")
check(r.get("status") == "ok" and aid, "K04c automation saved", r)
r = call("automations", "automations", "run_now", {"id": aid, "data": None, "nn_sessionid": ""})
print("  run_now reply keys:", sorted(r.keys()), sorted((r.get("data") or {}).keys()) if isinstance(r.get("data"), dict) else r.get("data"))
run = r.get("run") or ((r.get("data") or {}).get("run") if isinstance(r.get("data"), dict) else r.get("data")) or (r.get("data") or {}).get("id") if isinstance(r.get("data"), dict) else r.get("run")
check(r.get("status") == "ok" and run, "K04d run started", r)
rec = {}
for _ in range(40):
    time.sleep(1)
    rec = call("automations", "runs", "get", {"run": run})
    runrec = rec.get("run") if isinstance(rec.get("run"), dict) else rec.get("data") if isinstance(rec.get("data"), dict) else rec
    if runrec.get("status") in ("ok", "failed", "cancelled"):
        break
steps = runrec.get("steps", [])
check(runrec.get("status") == "ok", "K04e the run is ok", {k: runrec.get(k) for k in ("status",)} | {"steps": [(s.get("id"), s.get("status"), s.get("error")) for s in steps]})
out2 = json.dumps(steps[1].get("output") if len(steps) > 1 else {})
check("from automation" in out2, "K04f step 2 lists the item step 1 created through the connector", out2[:300])
whole = json.dumps(runrec, ensure_ascii=False)
check(TOKEN not in whole and "••••" in whole, "K04g the run record shows the masked secret, never the token", whole[:600])

repo = Path(I) / "repositories" / "conn_fakesvc"
hist = subprocess.run(["git", "-C", str(repo), "log", "-p", "--all"], capture_output=True, text=True).stdout
tree = subprocess.run(["grep", "-rIl", TOKEN, str(repo), str(Path(I) / "data" / "conn_fakesvc") + "/", str(Path(I) / "conn_fakesvc") + "/src"], capture_output=True, text=True).stdout
check(TOKEN not in hist and not tree.strip(), "K05 the token is nowhere in the library, its crate source or its repo history")
nlog = subprocess.run(["git", "-C", str(repo), "log", "--oneline"], capture_output=True, text=True).stdout.strip().splitlines()
check(len(nlog) == 1, "K05b one commit in the connector's repo", nlog)
recs = list((Path(I) / "runtime" / "agent" / "connectors").glob("*.json"))
check(not any(TOKEN in p.read_text() for p in recs), "K08b no build record holds the pasted token")

after = []
for r_ in ["/home/gm/Desktop/newbound/repositories/automations-wt/ui-ro-5", "/home/gm/Desktop/newbound/repositories/newbound-agent-wt/automations-connectors",
           "/home/gm/Desktop/newbound/repositories/automations", "/home/gm/Desktop/newbound/repositories/newbound-agent"]:
    after.append("== " + r_)
    st = subprocess.run(["git", "-C", r_, "status", "--porcelain"], capture_output=True, text=True).stdout
    after.extend(l for l in st.splitlines())
before = (K / "k07-before.txt").read_text().splitlines()
check(after == before, "K07 git status of the other checkouts unchanged by the build", "\n".join(set(after) ^ set(before)))
print(f"{sum(res)} passed, {len(res) - sum(res)} failed")
