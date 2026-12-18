#!/usr/bin/env python3
"""Drive agent.connectors on nb-auto-5 as the model (Claude Code session = the real LLM).

    drv.py exec <lib> <ctl> <cmd> '<json args>'
    drv.py door <build> <tool> '<json args>'      (agent.connectors.call)
    drv.py door <build> <tool> @file.json          (args from a file)

Never prints the FakeSvc token: any occurrence in output is replaced with <TOKEN>.
"""
import http.cookiejar, json, sys, urllib.parse, urllib.request
from pathlib import Path

INST = Path("/home/gm/Desktop/nb-auto-5")
TOKFILE = Path(__file__).with_name("token")


def props(p):
    out = {}
    for line in p.read_text().splitlines():
        if "=" in line and not line.lstrip().startswith("#"):
            k, v = line.split("=", 1)
            out[k.strip()] = v.strip()
    return out


def record(lib, rid):
    padded = (rid + "_" * 16)[:16]
    p = INST / "data" / lib
    for i in range(4):
        p = p / padded[i * 4:i * 4 + 4]
    return json.loads((p / rid).read_text())


def cmd_id(lib, ctl, cmd):
    ctls = record(lib, "controls")["data"]["list"]
    cid = next(c["id"] for c in ctls if c["name"] == ctl)
    return next(c["id"] for c in record(lib, cid)["data"]["cmd"] if c["name"] == cmd)


base = "http://127.0.0.1:" + props(INST / "config.properties")["http_port"]
pw = props(INST / "users" / "admin.properties")["password"]
jar = http.cookiejar.CookieJar()
op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
op.open(base + "/app/login", urllib.parse.urlencode({"user": "admin", "pass": pw}).encode(), timeout=30).read()


def call(lib, ctl, cmd, args, timeout=900):
    body = urllib.parse.urlencode({"lib": lib, "id": cmd_id(lib, ctl, cmd), "args": json.dumps(args)}).encode() + b"&"
    return op.open(base + "/app/exec", body, timeout=timeout).read().decode()


def scrub(s):
    if TOKFILE.exists():
        t = TOKFILE.read_text().strip()
        if t:
            s = s.replace(t, "<TOKEN>")
    return s


def loadargs(a):
    return json.loads(Path(a[1:]).read_text()) if a.startswith("@") else json.loads(a)


if __name__ == "__main__":
    v = sys.argv[1]
    if v == "exec":
        out = call(sys.argv[2], sys.argv[3], sys.argv[4], loadargs(sys.argv[5]))
    elif v == "door":
        out = call("agent", "connectors", "call", {"build": sys.argv[2], "tool": sys.argv[3], "args": loadargs(sys.argv[4]), "nn_sessionid": ""})
    else:
        sys.exit("verb?")
    try:
        out = json.dumps(json.loads(out), indent=1, ensure_ascii=False)
    except Exception:
        pass
    print(scrub(out))
