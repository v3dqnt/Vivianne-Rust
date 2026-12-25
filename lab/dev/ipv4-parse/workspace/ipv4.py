"""Parsing of dotted-quad IPv4 addresses."""


def parse_ipv4(text):
    """Parse a dotted-quad address such as "10.0.0.1" into a tuple of four ints."""
    parts = text.split(".")
    if len(parts) != 4:
        raise ValueError(f"not an IPv4 address: {text!r}")
    octets = []
    for part in parts:
        if not part.isdigit():
            raise ValueError(f"bad octet {part!r} in {text!r}")
        value = int(part)
        if value > 255:
            raise ValueError(f"octet out of range in {text!r}")
        octets.append(value)
    return tuple(octets)


def format_ipv4(octets):
    """Render four ints as a dotted-quad string."""
    return ".".join(str(octet) for octet in octets)
