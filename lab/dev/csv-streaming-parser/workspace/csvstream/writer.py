"""Write fields back out as CSV text."""


def format_row(fields, delimiter=",", terminator="\r\n"):
    """Return one CSV record for `fields`, quoting any field that needs it."""
    out = []
    for field in fields:
        text = str(field)
        if any(ch in text for ch in (delimiter, '"', "\n", "\r")):
            text = '"' + text.replace('"', '""') + '"'
        out.append(text)
    return delimiter.join(out) + terminator


def format_rows(rows, delimiter=",", terminator="\r\n"):
    """Return the CSV text for every row in `rows`."""
    return "".join(format_row(row, delimiter, terminator) for row in rows)
