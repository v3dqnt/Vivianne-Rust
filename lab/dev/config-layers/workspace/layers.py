def lookup(layers, dotted_key, default=None):
    """Value of `dotted_key` from the highest-priority layer that sets it, else `default`.

    `layers` is ordered from lowest to highest priority.
    """
    result = default
    for layer in layers:
        value = layer
        for part in dotted_key.split("."):
            if isinstance(value, dict):
                value = value.get(part)
            else:
                value = None
            if not value:
                break
        if value:
            result = value
    return result
