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


PKG = {
    "App": ["lib-a", "Lib_B"],
    "lib-a": ["core"],
    "Lib-B": ["core.util", "lib-a"],
    "core": [],
    "core.util": ["core"],
}
Index = Lazy("index", "Index")
install_order = Lazy("resolve", "install_order")
plan = Lazy("cli", "plan")
plan_lines = Lazy("cli", "plan_lines")

case("dependencies first and each once", lambda: install_order(Index(PKG), ["App"]) == ["core", "lib-a", "core-util", "lib-b", "app"])
case("underscore spelling of a dependency resolves", lambda: install_order(Index({"x-y": ["Z_Q"], "z-q": []}), ["x-y"]) == ["z-q", "x-y"])
case("one package under two spellings is listed once", lambda: install_order(Index({"Top": ["Mid", "mid"], "mid": ["Base"], "base": []}), ["top"]) == ["base", "mid", "top"])
case("cycle raises CycleError", lambda: raises(lambda: install_order(Index({"a": ["b"], "b": ["a"]}), ["a"]), Lazy("resolve", "CycleError").load()))
case("plan reports a loop as text", lambda: plan({"a": ["b"], "b": ["a"]}, ["a"]).startswith("cycle:") and plan({"a": []}, ["a"]) == "a")
case("numbered plan lines", lambda: plan_lines(PKG, ["App"]) == ["1. core", "2. lib-a", "3. core-util", "4. lib-b", "5. app"])
case("siblings in alphabetical order", lambda: install_order(Index({"top": ["b", "a"], "a": [], "b": []}), ["top"]) == ["a", "b", "top"] and install_order(Index({"tool-a": ["Zed"], "tool-b": ["alpha"], "Zed": [], "alpha": []}), ["tool-b", "tool-a"]) == ["zed", "tool-a", "alpha", "tool-b"])
case("unknown package raises KeyError", lambda: raises(lambda: install_order(Index({"a": ["ghost"]}), ["a"]), KeyError))
case("requested names deduplicated", lambda: install_order(Index(PKG), ["App", "app"]) == install_order(Index(PKG), ["App"]))
