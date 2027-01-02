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


ROWS = {
    "single": [(10000, 10), (40000, 12), (None, 22)],
    "married": [(20000, 10), (80000, 12), (None, 22)],
}
CAP = {"single": 12000, "married": 24000}
GROSSES = range(0, 120001, 3777)
slices = Lazy("brackets", "slices")
bracket_rate = Lazy("brackets", "bracket_rate")
bracket_table = Lazy("brackets", "bracket_table")
tax_due = Lazy("tax", "tax_due")
marginal_rate = Lazy("tax", "marginal_rate")
summary = Lazy("report", "summary")


def oracle(gross, filing):
    taxable = max(0, gross - CAP[filing])
    total, low = 0, 0
    for top, rate in ROWS[filing]:
        high = taxable if top is None else min(taxable, top)
        total += max(0, high - low) * rate
        if top is None:
            break
        low = top
    return total


def marginal_oracle(gross, filing):
    taxable = max(0, gross - CAP[filing])
    for top, rate in ROWS[filing]:
        if top is None or taxable <= top:
            return rate


case("tax matches bracket sums", lambda: all(tax_due(g, f) == oracle(g, f) for f in ROWS for g in GROSSES))
case("slices cover taxable income", lambda: all(sum(a for a, _ in slices(ROWS[f], t)) == t and all(a > 0 for a, _ in slices(ROWS[f], t)) for f in ROWS for t in range(0, 90001, 1111)))
case("edge income stays in the lower bracket", lambda: marginal_rate(22000) == 10 and marginal_rate(44000, "married") == 10)
case("marginal rate follows taxable income", lambda: marginal_rate(45000) == 12 and marginal_rate(60000) == 22)
case("married edge at the upper bracket line", lambda: marginal_rate(104000, "married") == 12 and marginal_rate(110000, "married") == 22)
case("marginal rate matches the oracle over a sweep", lambda: all(marginal_rate(g, f) == marginal_oracle(g, f) for f in ROWS for g in range(12001, 130001, 997)))
case("summary agrees with tax and marginal", lambda: summary(45000)["marginal"] == 12 and summary(45000)["tax_cents"] == oracle(45000, "single") and summary(45000)["taxable"] == 33000)
case("net and effective figures", lambda: all(summary(g)["net_cents"] == g * 100 - oracle(g, "single") and abs(summary(g)["effective_pct"] - oracle(g, "single") / g) <= 0.01 for g in (1, 50000, 88888)))
case("bracket table text", lambda: bracket_table(ROWS["single"]) == ["0-10000 @10%", "10000-40000 @12%", "40000-and up @22%"] and bracket_table(ROWS["married"])[1] == "20000-80000 @12%")
