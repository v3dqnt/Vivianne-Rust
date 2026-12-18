"""Helpers for the Cookie request header."""


def parse_cookie_header(header):
    """Parse a Cookie header such as "a=1; b=2" into a dict of name -> value."""
    cookies = {}
    for part in header.split(";"):
        name, value = part.strip().split("=")
        cookies[name] = value
    return cookies


def format_cookie_header(cookies):
    """Build a Cookie header value from a dict of name -> value."""
    return "; ".join(f"{name}={value}" for name, value in cookies.items())


def get_cookie(header, name, default=None):
    """Look up one cookie by name in a Cookie header."""
    cookies = parse_cookie_header(header)
    return cookies.get(name, default)
