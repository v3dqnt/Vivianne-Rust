SHARED = "S"
EXCLUSIVE = "X"


def compatible(held, wanted):
    """Whether a lock held in mode `held` by one transaction lets another take `wanted`."""
    return held == SHARED or wanted == SHARED
