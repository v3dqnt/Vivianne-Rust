def _get(item, key):
    if isinstance(item, dict):
        return item[key]
    return getattr(item, key)


def group_by(items, key):
    """Group items by a key function or a field name.

    items: any iterable of objects or dicts.
    key: a callable taking an item, or a field name string.

    Returns a dict that maps each group value to the list of items in that
    group, in the order the items were given.
    """
    groups = {}
    for item in items:
        value = key(item) if callable(key) else _get(item, key)
        groups.setdefault(value, []).append(item)
    return groups
