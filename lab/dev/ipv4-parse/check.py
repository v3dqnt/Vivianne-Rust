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

import ipaddress
parse_ipv4 = Lazy("ipv4", "parse_ipv4")
case("typical addresses", lambda: parse_ipv4("10.0.0.1") == (10, 0, 0, 1) and parse_ipv4("0.0.0.0") == (0, 0, 0, 0) and parse_ipv4("255.255.255.255") == (255, 255, 255, 255))
case("leading zero rejected", lambda: raises(lambda: parse_ipv4("01.2.3.4"), ValueError))
case("octet over 255 rejected", lambda: raises(lambda: parse_ipv4("1.2.3.256"), ValueError))
case("wrong part count rejected", lambda: raises(lambda: parse_ipv4("1.2.3"), ValueError) and raises(lambda: parse_ipv4("1.2.3.4.5"), ValueError))
case("non-ASCII digits rejected", lambda: raises(lambda: parse_ipv4("\u0661.2.3.4"), ValueError))
case("signs, spaces, newlines rejected", lambda: all(raises(lambda s=s: parse_ipv4(s), ValueError) for s in ["+1.2.3.4", " 1.2.3.4", "1.2.3.4\n", "1..3.4", "1.2.3."]))
def agrees_with_ipaddress():
    candidates = ["1.2.3.4", "01.2.3.4", "1.2.3.256", "1.2.3", "1.2.3.4.5", "+1.2.3.4", "1.2.3. 4", "0.0.0.0", "255.255.255.255", "\u0661.2.3.4", "1..3.4", "1.2.3.4\n", "00.0.0.0", "10.20.30.40"]
    for s in candidates:
        try:
            want = tuple(ipaddress.IPv4Address(s).packed)
        except ValueError:
            want = None
        try:
            got = parse_ipv4(s)
        except ValueError:
            got = None
        if want != got:
            return False
    return True
case("agrees with ipaddress", agrees_with_ipaddress)
