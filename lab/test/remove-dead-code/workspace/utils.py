import textwrap


def _pad(text, width):
    return text.ljust(width)


def legacy_format(rows):
    return "\n".join(_pad(r, 20) for r in rows)


def wrap(text, width=40):
    return textwrap.fill(text, width)


def shout(text):
    return text.upper() + "!"
