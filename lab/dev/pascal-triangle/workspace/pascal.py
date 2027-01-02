"""Pascal's triangle."""


def pascal_rows(n):
    """Return the first `n` rows of Pascal's triangle as lists of ints."""
    rows = []
    for i in range(n):
        row = [1]
        for j in range(1, i):
            row.append(rows[i - 1][j - 1] + rows[i - 1][j])
        row.append(1)
        rows.append(row)
    return rows


def pascal_row(n):
    """Return row `n` (0-based) of Pascal's triangle."""
    return pascal_rows(n + 1)[n]


def row_total(n):
    """Sum of row `n` of Pascal's triangle."""
    return sum(pascal_row(n))
