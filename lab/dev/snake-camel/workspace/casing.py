"""Identifier case conversion."""
import re


def camel_to_snake(name):
    """Convert camelCase or PascalCase to snake_case."""
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name).lower()


def snake_to_camel(name):
    """Convert snake_case to camelCase."""
    parts = name.split("_")
    return parts[0] + "".join(p.capitalize() for p in parts[1:])


def is_camel_case(name):
    """True for a plain lowerCamelCase identifier."""
    return re.fullmatch(r"[a-z][a-zA-Z0-9]*", name) is not None


def is_snake_case(name):
    """True for lowercase words joined by single underscores."""
    return re.fullmatch(r"[a-z0-9]+(_[a-z0-9]+)*", name) is not None
