def top_k(items, k, key=None):
    """The k largest of `items`, largest first, like heapq.nlargest(k, items, key=key).

    Items whose key is None are skipped.
    """
    scored = [(x, key(x) if key else x) for x in items]
    scored = [pair for pair in scored if pair[1] is not None]
    scored.sort(key=lambda pair: pair[1])
    return [x for x, _ in scored[-k:][::-1]]
