from modes import EXCLUSIVE, compatible


class LockTable:
    """Locks per resource, plus a FIFO queue of requests that could not be granted yet."""

    def __init__(self):
        self.holders = {}  # resource -> {txn: mode}
        self.queue = {}  # resource -> [(txn, mode)] in arrival order

    def blockers(self, txn, resource, mode):
        """Other transactions whose lock on `resource` conflicts with `mode`."""
        held = self.holders.get(resource, {})
        return [other for other, other_mode in held.items() if not compatible(other_mode, mode)]

    def _grant(self, txn, resource, mode):
        held = self.holders.setdefault(resource, {})
        if txn in held and EXCLUSIVE in (held[txn], mode):
            mode = EXCLUSIVE
        held[txn] = mode

    def acquire(self, txn, resource, mode):
        """'granted' or 'waiting'. A waiting request is queued and granted by release()."""
        if self.blockers(txn, resource, mode) or self.queue.get(resource):
            self.queue.setdefault(resource, []).append((txn, mode))
            return "waiting"
        self._grant(txn, resource, mode)
        return "granted"

    def release(self, txn, resource):
        """Drop `txn`'s lock on `resource`, then grant queued requests in order while they fit."""
        self.holders.get(resource, {}).pop(txn, None)
        queue = self.queue.get(resource, [])
        while queue and not self.blockers(queue[0][0], resource, queue[0][1]):
            waiter, mode = queue.pop(0)
            self._grant(waiter, resource, mode)
