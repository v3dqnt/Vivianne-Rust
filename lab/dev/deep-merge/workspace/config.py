def merge(base, override):
    """`base` with `override` laid over it."""
    return {**base, **override}
