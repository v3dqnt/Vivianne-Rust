class MemoryStore:
    """The record of applied migration versions. Stands in for a table."""

    def __init__(self):
        self._applied = []

    def record(self, version):
        """Note that `version` has been applied."""
        self._applied.append(version)

    def applied_versions(self):
        """A copy of the applied versions, in the order they were recorded."""
        return list(self._applied)

    def __repr__(self):
        return f"MemoryStore({self._applied!r})"
