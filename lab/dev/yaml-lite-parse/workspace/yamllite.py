"""A tiny reader for flat `key: value` config files."""


def parse(text):
    """Parse a flat `key: value` document into a dict."""
    result = {}
    for line in text.splitlines():
        line = line.split("#")[0].strip()
        if not line:
            continue
        key, value = line.split(":")
        result[key.strip()] = value.strip()
    return result


def load(path):
    """Read the file at `path` and parse it."""
    with open(path, encoding="utf8") as handle:
        return parse(handle.read())


def keys(text):
    """The keys of a flat document, in order."""
    return list(parse(text))
