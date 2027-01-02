def table_prefix(table):
    """Every cache key that belongs to `table` starts with this."""
    return table + ":"


def record_key(table, id):
    """Key for one record."""
    return table_prefix(table) + f"id={id}"


def query_key(table, **where):
    """Key for a list query. Lists are stored apart from the table's records."""
    return table + "?" + "&".join(f"{k}={where[k]}" for k in where)
