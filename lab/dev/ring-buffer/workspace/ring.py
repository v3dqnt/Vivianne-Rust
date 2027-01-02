class RingBuffer:
    """Fixed-size buffer that keeps only the newest `capacity` items."""

    def __init__(self, capacity):
        self.capacity = capacity
        self._items = [None] * max(capacity, 0)
        self._start = 0
        self._count = 0

    def push(self, item):
        if self.capacity == 0:
            return
        if self._count < self.capacity:
            self._items[(self._start + self._count) % self.capacity] = item
            self._count += 1
        else:
            self._items[self._start] = item

    def to_list(self):
        return self._items[: self._count]

    def __len__(self):
        return self._count
