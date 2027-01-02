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
Runner = Lazy("runner", "Runner")
MemoryStore = Lazy("store", "MemoryStore")

VERS = [str(i) for i in range(1, 13)]

def make_files(versions, seed):
    order = list(versions)
    random.Random(seed).shuffle(order)
    return {f"{v}_step.sql": f"SQL {v}" for v in order}

def session(store=None, fail_on=None):
    log = []
    def execute(sql):
        if sql == fail_on:
            raise RuntimeError("boom")
        log.append(sql)
    store = MemoryStore() if store is None else store
    return Runner(store, execute), log, store

def numeric_order():
    for seed in range(6):
        runner, log, store = session()
        if runner.run(make_files(VERS, seed)) != VERS:
            return False
    return True
case("applies in numeric order", numeric_order)

def pending_after_nine():
    store = MemoryStore()
    for v in [str(i) for i in range(1, 10)]:
        store.record(v)
    runner, log, _ = session(store)
    return runner.run(make_files(VERS, 3)) == ["10", "11", "12"]
case("resumes after 9 with 10 to 12", pending_after_nine)

def target_is_numeric():
    runner, log, store = session()
    return runner.run(make_files(VERS, 4), target="10") == [str(i) for i in range(1, 11)]
case("target 10 stops after 10", target_is_numeric)

def failure_keeps_progress():
    runner, log, store = session(fail_on="SQL 3")
    try:
        runner.run(make_files(["1", "2", "3", "4"], 0))
    except RuntimeError:
        pass
    return store.applied_versions() == ["1", "2"] and log == ["SQL 1", "SQL 2"]
case("progress survives a failed migration", failure_keeps_progress)

def rerun_applies_rest():
    files = make_files(["1", "2", "3", "4"], 1)
    runner, log, store = session(fail_on="SQL 3")
    try:
        runner.run(files)
    except RuntimeError:
        pass
    runner2, log2, _ = session(store)
    return (runner2.run(files) == ["3", "4"] and log2 == ["SQL 3", "SQL 4"]
            and store.applied_versions() == ["1", "2", "3", "4"])
case("rerun after a failure applies only the rest", rerun_applies_rest)

def mixed_sessions():
    allv = [str(i) for i in range(1, 25)]
    for seed in range(4):
        store = MemoryStore()
        for v in allv[: seed + 1]:
            store.record(v)
        runner, log, _ = session(store)
        if runner.run(make_files(allv, seed)) != allv[seed + 1:]:
            return False
        if store.applied_versions() != allv:
            return False
    return True
case("partial history then a full run in numeric order", mixed_sessions)

def skips_applied():
    store = MemoryStore()
    store.record("1")
    store.record("2")
    runner, log, _ = session(store)
    return runner.run(make_files(["1", "2", "3"], 2)) == ["3"] and log == ["SQL 3"]
case("already applied versions are not run again", skips_applied)

def clean_run():
    runner, log, store = session()
    got = runner.run(make_files(["1", "2", "3"], 5))
    return (got == ["1", "2", "3"] and log == ["SQL 1", "SQL 2", "SQL 3"]
            and store.applied_versions() == ["1", "2", "3"])
case("clean run applies and records in order", clean_run)

def other_files_ignored():
    files = {"README.md": "x", "notes.txt": "y", "1_init.sql": "SQL 1",
             "bad_name.sql": "z", "2_next.sql": "SQL 2"}
    runner, log, store = session()
    return runner.run(files) == ["1", "2"] and log == ["SQL 1", "SQL 2"]
case("non-migration files are ignored", other_files_ignored)
