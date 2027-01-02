def shortest_path(grid, start, goal):
    """Fewest steps from `start` to `goal`, moving up, down, left or right.

    `grid` is a list of equal-length strings where '#' is a wall. `start` and `goal`
    are (row, col) tuples. Returns the step count, or None if `goal` cannot be reached.
    """
    rows, cols = len(grid), len(grid[0])
    if grid[start[0]][start[1]] == "#":
        return None
    seen = {start}
    stack = [(start, 0)]
    while stack:
        (r, c), steps = stack.pop()
        if (r, c) == goal:
            return steps
        for dr, dc in ((0, 1), (1, 0), (0, -1), (-1, 0)):
            nr, nc = r + dr, c + dc
            if nr < rows and nc < cols and grid[nr][nc] != "#" and (nr, nc) not in seen:
                seen.add((nr, nc))
                stack.append(((nr, nc), steps + 1))
    return None
