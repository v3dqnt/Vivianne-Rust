from keys import record_key, query_key


class Service:
    """Reads and writes records through a cache in front of the store."""

    def __init__(self, store, cache):
        self.store = store
        self.cache = cache

    def get(self, table, id):
        key = record_key(table, id)
        hit = self.cache.get(key)
        if hit is not None:
            return hit
        row = self.store.get(table, id)
        if row is not None:
            self.cache.set(key, row)
        return row

    def find(self, table, **where):
        key = query_key(table, **where)
        hit = self.cache.get(key)
        if hit is not None:
            return hit
        rows = self.store.query(table, **where)
        self.cache.set(key, rows)
        return rows

    def update(self, table, id, **changes):
        """Change fields of one row and drop what the cache holds for it."""
        row = self.store.get(table, id)
        row.update(changes)
        self.store.put(table, id, row)
        self.cache.delete(record_key(table, id))
        return row
