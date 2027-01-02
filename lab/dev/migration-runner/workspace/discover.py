import re

PATTERN = re.compile(r"^(\d+)_([\w-]+)\.sql$")


def version_key(version):
    """Sort key for a migration version string such as "2" or "10"."""
    return version


def parse_name(filename):
    """Return (version, name) for a file such as "0002_add_users.sql", or None."""
    m = PATTERN.match(filename)
    return (m.group(1), m.group(2)) if m else None


def discover(files):
    """`files` maps filename to SQL text. Returns (version, name, sql) tuples in apply order."""
    found = []
    for filename, sql in files.items():
        parsed = parse_name(filename)
        if parsed is not None:
            found.append((parsed[0], parsed[1], sql))
    found.sort(key=lambda item: version_key(item[0]))
    return found


def pending(discovered, applied):
    """Migrations newer than the newest applied version, in order."""
    if not applied:
        return list(discovered)
    newest = max(applied, key=version_key)
    return [m for m in discovered if version_key(m[0]) > version_key(newest)]


def versions(discovered):
    """The version strings of `discovered`, in order."""
    return [item[0] for item in discovered]
