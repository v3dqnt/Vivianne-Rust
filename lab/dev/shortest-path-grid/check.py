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
from collections import deque

shortest_path = Lazy("grid", "shortest_path")


def bfs(grid, start, goal):
    rows, cols = len(grid), len(grid[0])
    if grid[start[0]][start[1]] == "#" or grid[goal[0]][goal[1]] == "#":
        return None
    dist = {start: 0}
    queue = deque([start])
    while queue:
        r, c = queue.popleft()
        if (r, c) == goal:
            return dist[(r, c)]
        for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nr, nc = r + dr, c + dc
            if 0 <= nr < rows and 0 <= nc < cols and grid[nr][nc] != "#" and (nr, nc) not in dist:
                dist[(nr, nc)] = dist[(r, c)] + 1
                queue.append((nr, nc))
    return None


def random_case(seed):
    rnd = random.Random(seed)
    n, m = rnd.randint(2, 8), rnd.randint(2, 8)
    grid = ["".join("#" if rnd.random() < 0.3 else "." for _ in range(m)) for _ in range(n)]
    start = (rnd.randrange(n), rnd.randrange(m))
    goal = (rnd.randrange(n), rnd.randrange(m))
    return grid, start, goal


FIXED = ["..#.", ".##.", "...#", "#..."]

case("fixed grid, shortest is 6", lambda: shortest_path(FIXED, (0, 0), (3, 3)) == 6)
case("random grids match BFS", lambda: all(shortest_path(g, s, t) == bfs(g, s, t) for g, s, t in (random_case(i) for i in range(300))))
case("start equals goal", lambda: shortest_path(["..."], (0, 1), (0, 1)) == 0)
case("goal on a wall", lambda: shortest_path(["..#"], (0, 0), (0, 2)) is None)
case("start on a wall", lambda: shortest_path(["#.."], (0, 0), (0, 2)) is None)
case("unreachable goal", lambda: shortest_path([".#.", "###", "..."], (0, 0), (2, 2)) is None)
