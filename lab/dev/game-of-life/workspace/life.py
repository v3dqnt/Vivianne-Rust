def step(grid, wrap=False):
    """Return the next generation of a grid of 0 and 1 values.

    grid: a list of equal-length lists of 0 and 1.
    wrap: when False, cells outside the grid count as dead.
    """
    rows = len(grid)
    cols = len(grid[0]) if rows else 0
    new = []
    for r in range(rows):
        out_row = []
        for c in range(cols):
            count = 0
            for dr in (-1, 0, 1):
                for dc in (-1, 0, 1):
                    rr, cc = r + dr, c + dc
                    if wrap:
                        rr %= rows
                        cc %= cols
                    count += grid[rr][cc]
            alive = grid[r][c]
            out_row.append(1 if count == 3 or (alive and count == 2) else 0)
        new.append(out_row)
    return new
