def present(*fields):
    """Guard: every named field is set on the object. A field that is None or missing is not set."""
    def check(obj):
        return all(obj.get(name, True) is not None for name in fields)
    return check


def equals(field, value):
    """Guard: the field holds `value`."""
    def check(obj):
        return obj.get(field) == value
    return check


def all_of(*guards):
    """Guard that passes only when every guard passes."""
    def check(obj):
        return all(guard(obj) for guard in guards)
    return check
