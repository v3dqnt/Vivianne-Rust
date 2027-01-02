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

parse_rows = Lazy("csvstream", "parse_rows")
parse_stream = Lazy("csvstream", "parse_stream")
format_row = Lazy("csvstream", "format_row")

SAMPLE = 'id,note\r\n1,"two\r\nlines"\r\n\r\n2,"say ""hi"""\r\n3,last'
EXPECT = [["id", "note"], ["1", "two\r\nlines"], ["2", 'say "hi"'], ["3", "last"]]

def chunked():
    for cut in range(len(SAMPLE) + 1):
        if list(parse_stream([SAMPLE[:cut], SAMPLE[cut:]])) != EXPECT:
            return False
    return list(parse_stream(list(SAMPLE))) == EXPECT

case("crlf quoted newline kept", lambda: parse_rows('"x\r\ny",z\r\n') == [["x\r\ny", "z"]])
case("escaped quote", lambda: parse_rows('"a""b",c\n') == [['a"b', "c"]])
case("blank lines skipped", lambda: parse_rows("a,b\n\nc,d\n") == [["a", "b"], ["c", "d"]])
case("blank line inside quotes kept", lambda: parse_rows('"x\n\ny"\n') == [["x\n\ny"]])
case("plain crlf has no stray cr", lambda: parse_rows("a,b\r\nc,d\r\n") == [["a", "b"], ["c", "d"]])
case("unterminated last record", lambda: parse_rows('a,b\n"c\nd"') == [["a", "b"], ["c\nd"]])
case("custom delimiter keeps crlf in quotes", lambda: parse_rows('a;"x\r\ny";b\r\n', delimiter=";") == [["a", "x\r\ny", "b"]])
case("chunked stream matches whole parse", chunked)
case("writer output parses back", lambda: parse_rows(format_row(["x\r\ny", 'q"', "z"])) == [["x\r\ny", 'q"', "z"]])
