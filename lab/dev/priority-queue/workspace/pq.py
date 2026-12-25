import heapq


class PriorityQueue:
    """Min-priority queue: pop() returns the item with the smallest priority."""

    def __init__(self):
        self._heap = []

    def __len__(self):
        return len(self._heap)

    def push(self, item, priority):
        heapq.heappush(self._heap, (priority, item))

    def pop(self):
        return heapq.heappop(self._heap)[1]

    def peek(self):
        return self._heap[0][1]
