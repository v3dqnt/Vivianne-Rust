class Store:
    """Stands in for a database. Counts reads so a test can tell a cache hit from a query."""

    def __init__(self, tables=None):
        self.tables = {} if tables is None else tables
        self.reads = 0

    def get(self, table, id):
        """A copy of one row, or None if it does not exist."""
        self.reads += 1
        row = self.tables.get(table, {}).get(id)
        return None if row is None else dict(row)

    def query(self, table, **where):
        """Copies of every row whose fields equal all of `where`, sorted by id."""
        self.reads += 1
        rows = self.tables.get(table, {})
        return [dict(rows[i]) for i in sorted(rows)
                if all(rows[i].get(k) == v for k, v in where.items())]

    def put(self, table, id, row):
        self.tables.setdefault(table, {})[id] = dict(row)
