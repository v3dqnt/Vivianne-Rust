def wait_edges(table):
    """{waiting txn: sorted transactions it is waiting for}, from every queued request."""
    edges = {}
    for resource, queue in table.queue.items():
        for txn, mode in queue:
            for other in table.blockers(txn, resource, mode):
                edges.setdefault(txn, set()).add(other)
    return {txn: sorted(others) for txn, others in edges.items()}


def find_deadlock(edges):
    """Sorted transactions forming one wait cycle, or None."""

    def walk(node, path):
        for nxt in edges.get(node, []):
            if nxt in path:
                return path[path.index(nxt):]
            found = walk(nxt, path + [nxt])
            if found:
                return found
        return None

    for start in sorted(edges):
        found = walk(start, [start])
        if found:
            return sorted(found)
    return None


def victim(cycle):
    """Transaction to abort: the youngest, which has the highest id."""
    return max(cycle)


def waiting_on(table, txn):
    """Resources where `txn` has a queued request, sorted."""
    return sorted(resource for resource, queue in table.queue.items() if any(t == txn for t, _ in queue))


def describe_cycle(cycle):
    """Human text for a cycle, e.g. 'T1 -> T2 -> T1'."""
    if not cycle:
        return "no cycle"
    return " -> ".join(f"T{t}" for t in cycle + [cycle[0]])
