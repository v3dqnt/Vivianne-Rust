WAREHOUSES = ["north", "south", "east"]


class Stock:
    """Units on hand, keyed by (warehouse, sku)."""

    def __init__(self, levels):
        self.levels = dict(levels)

    def on_hand(self, sku):
        """Units of `sku` per warehouse, in WAREHOUSES order."""
        return {w: self.levels.get((w, sku), 0) for w in WAREHOUSES}

    def allocate(self, sku, qty):
        """Take `qty` units of `sku`, earliest warehouse first.

        Returns [(warehouse, taken)], or None when there is not enough on hand.
        """
        plan, need = [], qty
        for w in WAREHOUSES:
            take = min(need, self.levels.get((w, sku), 0))
            if take:
                self.levels[(w, sku)] -= take
                plan.append((w, take))
                need -= take
        return plan if need == 0 else None

    def release(self, sku, plan):
        """Put back the units an allocate() call returned."""
        for w, taken in plan:
            self.levels[(w, sku)] = self.levels.get((w, sku), 0) + taken
