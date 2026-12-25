"""A seating plan.

Each row is a string of cells: 'A' is a free seat, 'x' a taken seat and '_' an aisle.
"""


class Plan:
    def __init__(self, layout):
        self.rows = [list(row) for row in layout]

    def runs(self, row):
        """Return (start, length) for each run of free seats in `row`.

        A run is a block of seats that can be sat in together.
        """
        found, start = [], None
        for i, cell in enumerate(self.rows[row] + ["x"]):
            if cell != "x":
                if start is None:
                    start = i
            elif start is not None:
                found.append((start, i - start))
                start = None
        return found

    def take(self, row, start, length):
        """Mark `length` seats from `start` in `row` as taken."""
        for i in range(start, start + length):
            self.rows[row][i] = "x"

    def release(self, row, start, length):
        """Make `length` seats from `start` in `row` free again."""
        for i in range(start, start + length):
            self.rows[row][i] = "A"

    def free_count(self):
        """How many seats are free across the whole plan."""
        return sum(row.count("A") for row in self.rows)

    def render(self):
        """The plan as a list of strings, one per row."""
        return ["".join(row) for row in self.rows]
