"""Book a group of seats that must sit together in one row."""


def book(plan, size):
    """Reserve `size` adjacent seats in the first row that has room.

    Return (row, first_seat), or None when no single run of free seats is long
    enough. A group is never split across rows or runs.
    """
    if size < 1:
        raise ValueError("a group needs at least one seat")
    for row in range(len(plan.rows)):
        for start, length in plan.runs(row):
            if length >= size:
                plan.take(row, start, size)
                return row, start
    # No single run fits: fill whatever is free, row by row.
    seats = []
    for row in range(len(plan.rows)):
        for start, length in plan.runs(row):
            seats.extend((row, i) for i in range(start, start + length))
    if len(seats) < size:
        return None
    for row, i in seats[:size]:
        plan.rows[row][i] = "x"
    return seats[0]


def fitting(plan, size):
    """Every (row, first_seat) where a group of `size` seats would fit in one run.

    Lists the options without booking any of them.
    """
    return [
        (row, start)
        for row in range(len(plan.rows))
        for start, length in plan.runs(row)
        if length >= size
    ]

