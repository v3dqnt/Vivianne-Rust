class CycleError(Exception):
    """Packages depend on each other in a loop."""


def install_order(index, requested):
    """Every package needed for `requested`, dependencies first, siblings in alphabetical order.

    Unknown names raise KeyError; a loop raises CycleError.
    """
    order, done, trail = [], set(), []

    def visit(name):
        if name in done:
            return
        if name in trail:
            raise CycleError(" -> ".join(trail[trail.index(name):] + [name]))
        trail.append(name)
        for dep in sorted(set(index.deps(name))):
            visit(dep)
        trail.pop()
        done.add(name)
        order.append(name)

    for name in sorted(requested):
        visit(name)
    return order
