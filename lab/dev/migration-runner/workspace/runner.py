from discover import discover, pending, version_key


class Runner:
    """Applies pending migrations to a store. `execute(sql)` runs one migration and may raise."""

    def __init__(self, store, execute):
        self.store = store
        self.execute = execute

    def run(self, files, target=None):
        """Apply what is pending, stopping after `target` if given. Returns the versions applied."""
        todo = pending(discover(files), self.store.applied_versions())
        applied = []
        for version, name, sql in todo:
            if target is not None and version_key(version) > version_key(target):
                break
            self.execute(sql)
            applied.append(version)
        for version in applied:
            self.store.record(version)
        return applied

    def status(self):
        """The applied versions, as the store records them."""
        return self.store.applied_versions()
