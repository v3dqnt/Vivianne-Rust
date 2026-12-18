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
can = Lazy("acl", "can")
grant = Lazy("acl", "grant")
deny = Lazy("acl", "deny")

ADMIN = {"roles": ["admin"], "team": "red"}
VIEWER = {"roles": ["viewer"], "team": "red"}
AUDITOR = {"roles": ["auditor"], "team": "red"}

def grant_copy():
    user = {"roles": ["viewer"], "team": "red"}
    before = copy.deepcopy(user)
    grant(user, "write")
    deny(user, "read")
    return user == before

case("admin reads own team", lambda: can(ADMIN, "read", {"team": "red"}))
case("shared record open to team member", lambda: can(VIEWER, "read", {"team": None}))
case("viewer blocked on other team", lambda: not can(VIEWER, "read", {"team": "blue"}))
case("auditor reads other team", lambda: can(AUDITOR, "read", {"team": "blue"}))
case("admin reads other team", lambda: can(ADMIN, "read", {"team": "blue"}))
case("deny beats a role", lambda: not can(deny(ADMIN, "read"), "read", {"team": "red"}))
case("deny cross_team blocks auditor", lambda: not can(deny(AUDITOR, "cross_team"), "read", {"team": "blue"}))
case("grant and deny leave input alone", grant_copy)
case("grant works with a role", lambda: can(grant(VIEWER, "write"), "write", {"team": "red"}))
