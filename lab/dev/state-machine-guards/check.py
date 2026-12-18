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
Book = Lazy("orders", "Book")
machine = Lazy("machine")
present = Lazy("guards", "present")
RULES = {
    ("new", "pay"): ("paid", ("amount",)),
    ("new", "cancel"): ("cancelled", ()),
    ("paid", "ship"): ("shipped", ("address", "amount")),
    ("paid", "cancel"): ("cancelled", ()),
    ("shipped", "deliver"): ("delivered", ()),
}

def paid_order_without_address():
    book = Book()
    book.add(1, {"amount": 5})
    book.fire(1, "pay")
    return book

def refused_ship_keeps_state():
    book = paid_order_without_address()
    return (raises(lambda: book.fire(1, "ship"), machine.GuardFailed)
            and book.orders[1].machine.state == "paid")
case("refused ship leaves the order in paid", refused_ship_keeps_state)

def refused_ship_keeps_history():
    book = paid_order_without_address()
    raises(lambda: book.fire(1, "ship"), machine.GuardFailed)
    return book.orders[1].machine.history == [("pay", "paid")]
case("refused ship adds nothing to history", refused_ship_keeps_history)

def missing_address_blocks_ship():
    book = paid_order_without_address()
    return raises(lambda: book.fire(1, "ship"), machine.GuardFailed)
case("missing address blocks shipping", missing_address_blocks_ship)

def none_address_blocks_ship():
    book = Book()
    book.add(1, {"amount": 5, "address": None})
    book.fire(1, "pay")
    return raises(lambda: book.fire(1, "ship"), machine.GuardFailed)
case("address set to None blocks shipping", none_address_blocks_ship)

def ship_with_address_works():
    book = Book()
    book.add(1, {"amount": 5, "address": "Elm St"})
    book.fire(1, "pay")
    return book.fire(1, "ship") == "shipped" and book.fire(1, "deliver") == "delivered"
case("ship with an address still works", ship_with_address_works)

def unknown_transition_untouched():
    book = Book()
    book.add(1, {"amount": 5, "address": "Elm St"})
    if not raises(lambda: book.fire(1, "ship"), machine.TransitionError):
        return False
    order = book.orders[1]
    return order.machine.state == "new" and order.machine.history == []
case("unknown transition raises and changes nothing", unknown_transition_untouched)

def legal_path_history():
    book = Book()
    book.add(1, {"amount": 5, "address": "Elm St"})
    for event in ["pay", "ship", "deliver"]:
        book.fire(1, event)
    return (book.orders[1].machine.history == [("pay", "paid"), ("ship", "shipped"), ("deliver", "delivered")]
            and book.by_state() == {"delivered": 1})
case("full legal path records each step", legal_path_history)

def random_books_match_model():
    for seed in range(15):
        rng = random.Random(seed)
        book = Book()
        model = {}
        for oid in range(3):
            data = {}
            if rng.random() < 0.7:
                data["amount"] = rng.choice([5, 0, 12])
            if rng.random() < 0.6:
                data["address"] = rng.choice(["Elm St", None])
            book.add(oid, data)
            model[oid] = ["new", data]
        for _ in range(25):
            oid = rng.randrange(3)
            event = rng.choice(["pay", "ship", "cancel", "deliver"])
            state, data = model[oid]
            rule = RULES.get((state, event))
            if rule is None:
                expect = "error"
            elif any(data.get(f) is None for f in rule[1]):
                expect = "refused"
            else:
                expect = "ok"
                model[oid][0] = rule[0]
            try:
                book.fire(oid, event)
                got = "ok"
            except Exception as exc:
                if isinstance(exc, machine.TransitionError):
                    got = "error"
                elif isinstance(exc, machine.GuardFailed):
                    got = "refused"
                else:
                    got = "crash"
            if got != expect or book.orders[oid].machine.state != model[oid][0]:
                return False
    return True
case("random events on random orders match the rules", random_books_match_model)

def refused_ship_counts():
    book = Book()
    book.add(1, {"amount": 5})
    book.add(2, {})
    book.fire(1, "pay")
    raises(lambda: book.fire(1, "ship"), machine.GuardFailed)
    return book.by_state() == {"paid": 1, "new": 1}
case("state counts ignore a refused ship", refused_ship_counts)
