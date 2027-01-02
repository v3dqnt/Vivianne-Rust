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

import random
Service = Lazy("service", "Service")
Store = Lazy("store", "Store")
Cache = Lazy("cache", "Cache")

def seeded_store():
    return Store({
        "user": {1: {"id": 1, "name": "Ann", "team": 1, "active": True},
                 2: {"id": 2, "name": "Bo", "team": 2, "active": True},
                 3: {"id": 3, "name": "Cy", "team": 1, "active": False}},
        "team": {1: {"id": 1, "name": "Red"}, 2: {"id": 2, "name": "Blue"}},
    })

def ids(rows):
    return [r["id"] for r in rows]

def repeat_read_cached():
    store = seeded_store()
    svc = Service(store, Cache())
    svc.get("user", 1)
    svc.get("user", 1)
    return store.reads == 1
case("repeat record read is served from cache", repeat_read_cached)

def list_fresh_after_rename():
    store = seeded_store()
    svc = Service(store, Cache())
    if [r["name"] for r in svc.find("user", team=1)] != ["Ann", "Cy"]:
        return False
    svc.update("user", 1, name="Bea")
    return [r["name"] for r in svc.find("user", team=1)] == ["Bea", "Cy"]
case("team list shows a rename straight away", list_fresh_after_rename)

def same_filters_other_order_cached():
    store = seeded_store()
    svc = Service(store, Cache())
    a = svc.find("user", team=1, active=True)
    b = svc.find("user", active=True, team=1)
    return store.reads == 1 and a == b
case("same filters in another order hit the cache", same_filters_other_order_cached)

def all_list_shapes_fresh():
    store = seeded_store()
    svc = Service(store, Cache())
    svc.find("user", team=1)
    svc.find("user", team=2)
    svc.find("user", active=True)
    svc.find("user", team=1, active=True)
    svc.update("user", 2, team=1)
    return [
        ids(svc.find("user", team=1)) == [1, 2, 3],
        ids(svc.find("user", team=2)) == [],
        ids(svc.find("user", active=True)) == [1, 2],
        ids(svc.find("user", team=1, active=True)) == [1, 2],
    ] == [True, True, True, True]
case("every list shape is fresh after an update", all_list_shapes_fresh)

def record_fresh_after_update():
    svc = Service(seeded_store(), Cache())
    svc.get("user", 1)
    svc.update("user", 1, name="Bea")
    return svc.get("user", 1)["name"] == "Bea"
case("record read is fresh after an update", record_fresh_after_update)

def unrelated_list_survives():
    store = seeded_store()
    svc = Service(store, Cache())
    svc.find("team", id=1)
    svc.update("user", 1, name="Bea")
    mid = store.reads
    svc.find("team", id=1)
    return store.reads == mid
case("cached team list survives a user update", unrelated_list_survives)

def unrelated_record_survives():
    store = seeded_store()
    svc = Service(store, Cache())
    svc.get("team", 2)
    svc.update("user", 1, name="Bea")
    mid = store.reads
    svc.get("team", 2)
    return store.reads == mid
case("cached team record survives a user update", unrelated_record_survives)

def update_returns_row():
    svc = Service(seeded_store(), Cache())
    row = svc.update("user", 3, active=True)
    return row["active"] is True and row["name"] == "Cy" and row["id"] == 3
case("update returns the changed row", update_returns_row)

def random_ops_match_store():
    for seed in range(6):
        rng = random.Random(seed)
        store = seeded_store()
        svc = Service(store, Cache())
        for _ in range(30):
            if rng.random() < 0.4:
                svc.update("user", rng.choice([1, 2, 3]),
                           team=rng.choice([1, 2]), active=rng.random() < 0.5)
            else:
                where = rng.choice([{"team": 1}, {"active": True},
                                    {"team": 2, "active": True}, {"active": False}])
                if ids(svc.find("user", **where)) != ids(store.query("user", **where)):
                    return False
    return True
case("random updates and lists always agree with the store", random_ops_match_store)
