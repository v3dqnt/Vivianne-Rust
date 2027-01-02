import json

from index import Index
from resolve import CycleError, install_order


def plan(packages, requested):
    """Space-separated install order, or 'cycle: ...' when the packages loop."""
    try:
        return " ".join(install_order(Index(packages), requested))
    except CycleError as err:
        return f"cycle: {err}"


def plan_lines(packages, requested):
    """Numbered install steps, one per line, for printing."""
    order = install_order(Index(packages), requested)
    return [f"{i}. {name}" for i, name in enumerate(order, 1)]


def plan_json(packages, requested):
    """The install order as a JSON list string, for other tools to read."""
    return json.dumps(install_order(Index(packages), requested))


def count_steps(packages, requested):
    """How many packages a plan would install."""
    return len(install_order(Index(packages), requested))


def report(packages, requested):
    """Header line plus the numbered steps, ready to print."""
    steps = plan_lines(packages, requested)
    return "\n".join([f"{len(steps)} packages to install", *steps])


def is_empty(packages, requested):
    """True when nothing at all needs installing."""
    return count_steps(packages, requested) == 0
