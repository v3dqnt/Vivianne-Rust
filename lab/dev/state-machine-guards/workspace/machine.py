class TransitionError(Exception):
    """No transition exists for this event from the current state."""


class GuardFailed(Exception):
    """A transition exists but its guard refused the object."""


class Machine:
    """Moves through states using a table of (state, event) -> (next_state, guard)."""

    def __init__(self, table, state):
        self.table = table
        self.state = state
        self.history = []

    def states(self):
        """Every state that appears in the table, sorted."""
        found = set()
        for (state, _), (next_state, _) in self.table.items():
            found.add(state)
            found.add(next_state)
        return sorted(found)

    def fire(self, event, obj):
        """Apply `event` to `obj` if the table allows it, and return the new state."""
        key = (self.state, event)
        if key not in self.table:
            raise TransitionError(f"no {event} from {self.state}")
        next_state, guard = self.table[key]
        self.state = next_state
        self.history.append((event, next_state))
        if guard is not None and not guard(obj):
            raise GuardFailed(f"{event} refused")
        return next_state
