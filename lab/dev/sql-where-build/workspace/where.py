OPS = {"eq": "=", "ne": "<>", "lt": "<", "lte": "<=", "gt": ">", "gte": ">="}


def build_where(filters):
    """SQL condition text (without the WHERE keyword) and its parameters for `filters`.

    A plain value means equality; `None` means IS NULL; a dict of operators such as
    {"gte": 18} or {"in": [1, 2]} applies each one. Conditions are joined with AND.
    """
    clauses, params = [], []
    for column, spec in filters.items():
        if isinstance(spec, dict):
            for op, value in spec.items():
                if op == "in":
                    marks = ", ".join("?" for _ in value)
                    clauses.append(f"{column} IN ({marks})")
                    params.extend(value)
                else:
                    clauses.append(f"{column} {OPS[op]} ?")
                    params.append(value)
        else:
            clauses.append(f"{column} = ?")
            params.append(spec)
    if not clauses:
        return "", []
    return " AND ".join(clauses), params
