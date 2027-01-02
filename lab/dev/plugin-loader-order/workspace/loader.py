from resolver import order


class Loader:
    """Sets up plugins in dependency order. A plugin whose setup raises is recorded in `failed`."""

    def __init__(self, plugins):
        self.plugins = plugins
        self.loaded = []
        self.failed = {}

    def load(self):
        """Run each plugin's setup in order and return the names that loaded."""
        for name in order(self.plugins):
            plugin = self.plugins[name]
            missing = [dep for dep in plugin.requires if dep in self.failed]
            if missing:
                continue
            try:
                plugin.setup()
                self.loaded.append(name)
            except Exception as exc:
                self.failed[name] = str(exc)
        return self.loaded

    def report(self):
        """A summary of the last load: what loaded and what did not."""
        return {"loaded": list(self.loaded), "failed": dict(self.failed)}
