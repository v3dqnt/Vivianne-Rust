def _section_name(line):
    if line.startswith("[") and line.endswith("]"):
        return line[1:-1]
    return None


def parse_ini(text):
    """Parse INI text into {section: {key: value}}. Keys before any
    [section] header go under the section ''."""
    result = {"": {}}
    current = result[""]
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith(("#", ";")):
            continue
        name = _section_name(line)
        if name is not None:
            current = result.setdefault(name, {})
            continue
        key, value = line.split("=")
        current[key.strip()] = value.strip()
    return result
