def normalize(name):
    """Canonical spelling of a package name, used for every lookup."""
    return name.strip().lower().replace(".", "-")


class Index:
    """Package entries keyed by canonical name; each value is the dependency names as written."""

    def __init__(self, packages):
        self.packages = {normalize(name): list(deps) for name, deps in packages.items()}

    def deps(self, name):
        """Dependency names of `name`; KeyError when the package is unknown."""
        return self.packages[normalize(name)]

    def dependents(self, name):
        """Canonical names of the packages that list `name` as a dependency."""
        key = normalize(name)
        return sorted(pkg for pkg, deps in self.packages.items() if key in [normalize(d) for d in deps])
