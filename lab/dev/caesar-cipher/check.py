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

encrypt = Lazy("cipher", "encrypt")
decrypt = Lazy("cipher", "decrypt")

case("basic shift", lambda: encrypt("abc xyz", 3) == "def abc")
case("case preserved", lambda: encrypt("Hello, World!", 1) == "Ifmmp, Xpsme!")
case("negative shift", lambda: encrypt("abc", -1) == "zab" and encrypt("ABC", -1) == "ZAB")
case("shift beyond 26", lambda: encrypt("Abc", 55) == encrypt("Abc", 3) == "Def")
case("non letters and non-ascii unchanged", lambda: encrypt("é 1-2_ß!", 5) == "é 1-2_ß!")
case("decrypt inverts encrypt", lambda: decrypt("Khoor, Zruog", 3) == "Hello, World" and decrypt(encrypt("The Quick Brown Fox", 7), 7) == "The Quick Brown Fox")
case("round trip for many shifts", lambda: all(decrypt(encrypt("Zz aA", k), k) == "Zz aA" for k in range(-30, 31)))
