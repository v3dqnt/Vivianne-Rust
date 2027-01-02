def topo_sort(graph):
    """graph maps each node to the nodes it depends on.

    Returns a list with every node in it, in an order where the
    dependencies of a node come before the node itself.
    """
    order = []
    seen = set()

    def visit(node):
        if node in seen:
            return
        seen.add(node)
        for dep in graph.get(node, []):
            visit(dep)
        order.append(node)

    for node in graph:
        visit(node)
    return order
