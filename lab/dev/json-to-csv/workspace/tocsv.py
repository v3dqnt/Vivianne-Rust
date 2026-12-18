def to_csv(records):
    """CSV text for a list of dicts: a header row, then one row per record."""
    if not records:
        return ""
    header = list(records[0].keys())
    lines = [",".join(header)]
    for rec in records:
        lines.append(",".join(str(rec.get(key, "")) for key in header))
    return "\n".join(lines) + "\n"
