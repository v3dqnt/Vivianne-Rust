def parse_line(line):
    """Parse one logfmt line (key=value pairs separated by whitespace) into a dict.

    Returns None for a blank line.
    """
    line = line.strip()
    if not line:
        return None
    out = {}
    for token in line.split(" "):
        if "=" not in token:
            continue
        key, value = token.split("=", 1)
        if value.lstrip("-").isdigit():
            value = int(value)
        out[key] = value
    return out
