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


L = {("north", "mug"): 2, ("south", "mug"): 3, ("south", "kettle"): 1, ("east", "tin"): 10}
Stock = Lazy("stock", "Stock")
fulfil = Lazy("orders", "fulfil")
order_grams = Lazy("orders", "order_grams")
shipment_cost = Lazy("shipping", "shipment_cost")


def fresh():
    return Stock(L)


def short_order_leaves_stock():
    s = fresh()
    try:
        fulfil(s, [("tin", 3), ("mug", 9)])
    except Exception:
        pass
    return s.on_hand("tin") == {"north": 0, "south": 0, "east": 10} and s.on_hand("mug") == {"north": 2, "south": 3, "east": 0}


def short_allocate_takes_nothing():
    s = fresh()
    return s.allocate("mug", 9) is None and s.on_hand("mug") == {"north": 2, "south": 3, "east": 0}


def retry_after_failure():
    s = fresh()
    try:
        fulfil(s, [("tin", 3), ("mug", 9)])
    except Exception:
        pass
    return fulfil(s, [("mug", 5)]) == {"parcels": {"north": 800, "south": 1200}, "shipping_cents": 1300}


def release_undoes_allocate():
    s = fresh()
    plan = s.allocate("mug", 4)
    s.release("mug", plan)
    return s.on_hand("mug") == {"north": 2, "south": 3, "east": 0}


case("heavy parcel pays per started kilogram", lambda: fulfil(fresh(), [("kettle", 1)]) == {"parcels": {"south": 1500}, "shipping_cents": 700} and shipment_cost(1000) == 600 and shipment_cost(1001) == 700)
case("order split across warehouses ships a parcel each", lambda: fulfil(fresh(), [("mug", 4)]) == {"parcels": {"north": 800, "south": 800}, "shipping_cents": 1200})
case("short order leaves stock as it was", short_order_leaves_stock)
case("allocate alone takes nothing when short", short_allocate_takes_nothing)
case("earliest warehouse used first", lambda: fresh().allocate("mug", 3) == [("north", 2), ("south", 1)])
case("retry after a failed order", retry_after_failure)
case("mixed order totals across lines and warehouses", lambda: fulfil(fresh(), [("mug", 4), ("tin", 2)]) == {"parcels": {"north": 800, "south": 800, "east": 500}, "shipping_cents": 1800})
case("stock release undoes allocate", release_undoes_allocate)
case("empty order and order weight", lambda: fulfil(fresh(), []) == {"parcels": {}, "shipping_cents": 0} and order_grams([("mug", 4), ("tin", 2)]) == 2100)
