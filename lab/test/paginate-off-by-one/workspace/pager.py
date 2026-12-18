def page(items, number, size):
    """The items on page `number`, `size` to a page."""
    start = number * size
    return items[start:start + size]
