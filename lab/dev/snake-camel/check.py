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

c2s = Lazy("casing", "camel_to_snake")
s2c = Lazy("casing", "snake_to_camel")
case("camel words and empty", lambda: c2s("helloWorld") == "hello_world" and c2s("hello") == "hello" and c2s("") == "")
case("pascal case", lambda: c2s("PascalCaseName") == "pascal_case_name")
case("run of capitals is one word", lambda: c2s("HTTPServerError") == "http_server_error")
case("digits stay with the word before", lambda: c2s("getHTTP2Response") == "get_http2_response")
case("existing underscores not doubled", lambda: c2s("Foo_Bar") == "foo_bar")
case("snake to camel", lambda: s2c("user_name") == "userName" and s2c("") == "")
case("edges, repeats and letter case", lambda: s2c("__private_name__") == "__privateName__" and s2c("user_ID") == "userID" and s2c("a__b") == "aB")
