from guards import all_of, present
from machine import Machine

TABLE = {
    ("new", "pay"): ("paid", present("amount")),
    ("new", "cancel"): ("cancelled", None),
    ("paid", "ship"): ("shipped", all_of(present("address"), present("amount"))),
    ("paid", "cancel"): ("cancelled", None),
    ("shipped", "deliver"): ("delivered", None),
}


class Order:
    """One order: its data and the machine that tracks its state."""

    def __init__(self, data, state="new"):
        self.data = dict(data)
        self.machine = Machine(TABLE, state)

    def fire(self, event):
        return self.machine.fire(event, self.data)


class Book:
    """Orders keyed by id."""

    def __init__(self):
        self.orders = {}

    def add(self, order_id, data, state="new"):
        self.orders[order_id] = Order(data, state)
        return self.orders[order_id]

    def fire(self, order_id, event):
        return self.orders[order_id].fire(event)

    def by_state(self):
        """How many orders sit in each state."""
        counts = {}
        for order in self.orders.values():
            state = order.machine.state
            counts[state] = counts.get(state, 0) + 1
        return counts
