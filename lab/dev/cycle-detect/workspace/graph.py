def find_cycle(graph):
    """Return one directed cycle in `graph` as a list of nodes, starting and ending on the same node, or None.

    `graph` maps each node to an iterable of the nodes it points to.
    """
    visited = set()
    path = []

    def visit(node):
        if node in visited:
            return None
        visited.add(node)
        path.append(node)
        for nxt in graph[node]:
            if nxt in path:
                return path[path.index(nxt):] + [nxt]
            found = visit(nxt)
            if found:
                return found
        path.pop()
        return None

    for start in graph:
        found = visit(start)
        if found:
            return found
    return None
