"""Group physical lines into records, and records into fields."""
from .lines import iter_lines


def parse_stream(chunks, delimiter=","):
    """Yield one list of fields per record, as the text chunks arrive."""
    record = None  # the physical lines of a record whose quotes are still open
    for line in iter_lines(chunks):
        if record is None:
            if not line.strip():
                continue
            record = line
        else:
            record = record + "\n" + line
        if record.count('"') % 2 == 0:
            yield split_fields(record, delimiter)
            record = None
    if record is not None:
        yield split_fields(record, delimiter)


def parse_rows(text, delimiter=","):
    """Return every record in `text` as a list of fields."""
    return list(parse_stream([text], delimiter))


def split_fields(record, delimiter=","):
    """Split one complete record into its fields, honouring quotes."""
    fields, cur, quoted, i = [], [], False, 0
    while i < len(record):
        ch = record[i]
        if quoted:
            if ch == '"' and record[i + 1 : i + 2] == '"':
                cur.append('"')
                i += 1
            elif ch == '"':
                quoted = False
            else:
                cur.append(ch)
        elif ch == '"':
            quoted = True
        elif ch == delimiter:
            fields.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
        i += 1
    fields.append("".join(cur))
    return fields
