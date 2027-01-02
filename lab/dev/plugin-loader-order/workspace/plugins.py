class Plugin:
    """A named unit with optional requirements and a setup callable."""

    def __init__(self, name, requires=(), setup=None):
        self.name = name
        self.requires = tuple(requires)
        self.setup = setup if setup is not None else (lambda: None)

    def describe(self):
        """One line for logs: the name, then what it needs."""
        needs = ", ".join(self.requires) or "nothing"
        return f"{self.name} <- {needs}"

    def __repr__(self):
        return f"Plugin({self.name!r})"


class Registry:
    """Plugins by name, remembering the order they were added."""

    def __init__(self):
        self.plugins = {}

    def add(self, plugin):
        """Register `plugin`. A second plugin with the same name replaces the first."""
        self.plugins[plugin.name] = plugin
        return plugin

    def names(self):
        """Registered names in the order they were first added."""
        return list(self.plugins)

    def get(self, name):
        return self.plugins[name]
