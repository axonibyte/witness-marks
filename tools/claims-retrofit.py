#!/usr/bin/env python3
"""Claims retrofitted onto the harness, evaluated and counted (spec §10 test 3).

Test 3 says claims may be too expensive to write. The plan's cheapest
experiment is to retrofit claims onto the part that produced the corpus and
count what `claim.verify` would have caught. This tool does the counting: it
reads a claims file, evaluates every claim through the witness-marks server
against the pinned model and the pinned provider, and reports what each one
says of the model as pinned and which logged incidents it cites.

THE COUNT IS COUNTED, NOT TYPED. Incidents are the DISTINCT ids cited across
every claim, each checked to exist in the corpus; a claim that cites nothing
says `catches = []` and is counted as a claim and not as coverage.

usage: claims-retrofit.py [--claims FILE] [--model FILE] [--corpus DIR]
                          [--server CMD] [--report]

exit codes, each meaning a different thing:
  0  every claim was evaluated; pass and fail are both answers
  3  a claim cites an incident the corpus does not hold
  4  a claim could not be evaluated: the server or the provider refused it, and
     a refusal is not a verdict about the model
  5  the claims file is malformed: a missing field, two claims of one name
  6  the server could not be started or stopped answering
"""
import json
import os
import subprocess
import sys
import tomllib

sys.dont_write_bytecode = True

E_CITATION = 3
E_REFUSED = 4
E_MALFORMED = 5
E_SERVER = 6
FIELDS = ("name", "expression", "range", "unit", "because", "catches")


def arg(args, flag, default):
    return args[args.index(flag) + 1] if flag in args else default


def corpus_ids(base):
    ids = set()
    for name in ("build.toml", "mcp.toml"):
        with open(os.path.join(base, name), "rb") as fh:
            ids |= {i["id"] for i in tomllib.load(fh)["incident"]}
    return ids


class Server:
    """One witness-marks server over stdio, one JSON-RPC line per request."""

    def __init__(self, cmd, root):
        env = dict(os.environ)
        env.setdefault("WM_PROVIDER_DIR", os.path.join(root, "provider"))
        self.proc = subprocess.Popen(
            cmd, cwd=root, env=env, text=True,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        self.n = 0

    def ask(self, method, params):
        self.n += 1
        self.proc.stdin.write(json.dumps(
            {"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        if not line:
            err = self.proc.stderr.read()[-800:]
            raise RuntimeError(f"the server closed its output on {method}: {err}")
        reply = json.loads(line)
        if "error" in reply:
            raise RuntimeError(f"{method}: {reply['error']}")
        return reply["result"]

    def close(self):
        try:
            self.proc.stdin.close()
            self.proc.wait(timeout=30)
        except Exception:
            self.proc.kill()


def main():
    args = sys.argv[1:]
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    claims_path = arg(args, "--claims", os.path.join(root, "tests/fixtures/can_cutter/claims.toml"))
    model = arg(args, "--model", os.path.join(root, "tests/fixtures/can_cutter/can_cutter.scad"))
    corpus = arg(args, "--corpus", os.path.join(root, "tests/corpus"))
    server_cmd = arg(args, "--server", "cargo run -q -p witness-marks").split()

    with open(claims_path, "rb") as fh:
        doc = tomllib.load(fh)
    claims = doc.get("claim") or []
    if not claims:
        print("claims-retrofit: the file declares no claims; nothing to count is not a count", file=sys.stderr)
        return E_MALFORMED
    names = set()
    for c in claims:
        for f in FIELDS:
            if f not in c:
                print(f"claims-retrofit: claim {c.get('name', '?')!r} has no `{f}`", file=sys.stderr)
                return E_MALFORMED
        if c["name"] in names:
            print(f"claims-retrofit: two claims are named {c['name']!r}", file=sys.stderr)
            return E_MALFORMED
        names.add(c["name"])

    known = corpus_ids(corpus)
    for c in claims:
        for cid in c["catches"]:
            if cid not in known:
                print(f"claims-retrofit: claim {c['name']!r} cites `{cid}`, which is not an "
                      f"incident in the corpus. A citation to nothing inflates the count",
                      file=sys.stderr)
                return E_CITATION

    try:
        srv = Server(server_cmd, root)
        srv.ask("initialize", {})
    except Exception as e:
        print(f"claims-retrofit: the server would not start ({' '.join(server_cmd)}): {e}", file=sys.stderr)
        return E_SERVER

    rows = []
    rc = 0
    try:
        for c in claims:
            try:
                result = srv.ask("tools/call", {"name": "claim.verify", "arguments": {
                    "model": os.path.abspath(model),
                    "claim": {"name": c["name"], "expression": c["expression"],
                              "range": c["range"], "unit": c["unit"], "because": c["because"]},
                    "inputs": {},
                }})
            except Exception as e:
                print(f"claims-retrofit: the server stopped answering at {c['name']!r}: {e}", file=sys.stderr)
                return E_SERVER
            env = result.get("structuredContent") or {}
            if env.get("status") == "refused":
                why = "; ".join(env.get("warnings") or [])
                print(f"claims-retrofit: {c['name']!r} was REFUSED, not evaluated: {why}", file=sys.stderr)
                rc = E_REFUSED
                rows.append((c["name"], None, "refused", c["catches"]))
                continue
            inner = env.get("value") or {}
            status = inner.get("status")
            if status == "refused":
                why = (inner.get("detail") or {}).get("because", "")
                print(f"claims-retrofit: {c['name']!r} could not be evaluated in the model: {why}", file=sys.stderr)
                rc = E_REFUSED
            rows.append((c["name"], inner.get("value"), status, c["catches"]))
    finally:
        srv.close()

    cited = sorted({cid for _, _, _, cs in rows for cid in cs})
    passed = sum(1 for r in rows if r[2] == "pass")
    failed = sum(1 for r in rows if r[2] == "fail")
    refused = sum(1 for r in rows if r[2] == "refused")
    if "--report" in args:
        print(f"-- {len(rows)} claim(s) against {os.path.basename(model)}: {passed} pass, {failed} fail, {refused} refused")
        for name, value, status, cs in rows:
            v = "-" if value is None else f"{value:.6g}"
            print(f"   {status:7} {v:>12}  {name}  [{', '.join(cs) if cs else 'cites nothing'}]")
        print(f"-- {len(cited)} distinct incident(s) cited of {len(known)} in the corpus: {', '.join(cited)}")
        print(f"-- {os.path.getsize(claims_path)} bytes of claims; started {doc.get('cost', {}).get('started', '?')}")
    if rc == 0:
        print(f"-- every one of {len(rows)} claim(s) evaluated ({passed} pass, {failed} fail); "
              f"{len(cited)} incident(s) cited")
    return rc


if __name__ == "__main__":
    sys.exit(main())
