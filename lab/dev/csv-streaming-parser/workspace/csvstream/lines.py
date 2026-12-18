"""Split a stream of text chunks into physical lines."""


def iter_lines(chunks):
    """Yield each physical line of the stream, without its line ending."""
    pending = ""
    for chunk in chunks:
        pending += chunk
        *done, pending = pending.split("\n")
        for line in done:
            yield line.rstrip("\r")
    if pending:
        yield pending.rstrip("\r")
