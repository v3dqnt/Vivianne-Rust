print("CHECK STARTED", flush=True)
import importlib, os, subprocess, sys
sys.path.insert(0, os.getcwd())

class Lazy:
    """The agent's code, loaded only when a criterion uses it: a module it broke fails each criterion, not the check."""
    def __init__(self, module, name=None):
        self.module, self.name = module, name
    def load(self):
        loaded = importlib.import_module(self.module)
        return getattr(loaded, self.name) if self.name else loaded
    def __call__(self, *args, **kwargs):
        return self.load()(*args, **kwargs)
    def __getattr__(self, attr):
        return getattr(self.load(), attr)

def case(name, check):
    try:
        ok = bool(check())
    except Exception:
        ok = False
    print(("PASS " if ok else "FAIL ") + name)

def raises(fn, error):
    try:
        fn()
    except error:
        return True
    return False

def sources():
    out = ""
    for root, _, files in os.walk("."):
        for f in files:
            if f.endswith(".py"):
                out += open(os.path.join(root, f), encoding="utf8").read()
    return out

import copy
AuditLog = Lazy("audit", "AuditLog")
redact = Lazy("audit", "redact")

def clock():
    return "2026-01-01T00:00:00Z"

def nested_list_masked():
    log = AuditLog(clock)
    e = log.append("ann", "login", {"attempts": [{"password": "hunter2"}]})
    return e["details"]["attempts"][0]["password"] == "***" and "hunter2" not in repr(e)

def chain_after_secret():
    log = AuditLog(clock)
    log.append("ann", "login", {"password": "x"})
    log.append("ann", "export", {"rows": 2})
    return log.verify()

def list_chain():
    log = AuditLog(clock)
    log.append("ann", "sync", {"tokens": [{"token": "t1"}, {"token": "t2"}]})
    log.append("bob", "sync", {"tokens": []})
    return log.verify() and log.events[0]["details"]["tokens"][1]["token"] == "***"

def tamper_caught():
    log = AuditLog(clock)
    log.append("ann", "login", {"n": 1})
    log.append("ann", "logout", {"n": 2})
    log.events[0]["actor"] = "bob"
    return not log.verify()

def query_dotted():
    log = AuditLog(clock)
    log.append("ann", "user.create")
    log.append("ann", "users.delete")
    return [e["action"] for e in log.query(action="user")] == ["user.create"]

def query_both():
    log = AuditLog(clock)
    log.append("ann", "user.create")
    log.append("bob", "user.create")
    found = log.query(actor="ann", action="user.create")
    return len(found) == 1 and found[0]["actor"] == "ann"

def links():
    log = AuditLog(clock)
    for i in range(3):
        log.append("ann", "tick", {"i": i})
    ev = log.events
    return [e["seq"] for e in ev] == [1, 2, 3] and ev[0]["prev"] == "0" * 64 and ev[1]["prev"] == ev[0]["hash"] and ev[2]["prev"] == ev[1]["hash"]

def redact_keeps():
    src = {"user": "ann", "tags": ["a", "b"], "n": 3, "auth": {"password": "p"}}
    before = copy.deepcopy(src)
    out = redact(src)
    return out == {"user": "ann", "tags": ["a", "b"], "n": 3, "auth": {"password": "***"}} and src == before

case("secret inside a list is masked", nested_list_masked)
case("chain verifies after a secret", chain_after_secret)
case("secret in list keeps chain valid", list_chain)
case("tampering is detected", tamper_caught)
case("secret keys match any case", lambda: redact({"Password": "x", "API_Key": "y", "note": "z"}) == {"Password": "***", "API_Key": "***", "note": "z"})
case("action filter matches dotted children only", query_dotted)
case("query by actor and action", query_both)
case("sequence and links intact", links)
case("redact keeps other values and input", redact_keeps)
