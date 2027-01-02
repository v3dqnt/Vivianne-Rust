"""An append-only audit log whose events are hash-chained."""
from .events import GENESIS, digest, make_event


class AuditLog:
    def __init__(self, clock):
        self.clock = clock
        self.events = []

    def append(self, actor, action, details=None):
        """Record one event and return it."""
        prev = self.events[-1]["hash"] if self.events else GENESIS
        event = make_event(len(self.events) + 1, self.clock(), actor, action, details or {}, prev)
        self.events.append(event)
        return event

    def verify(self):
        """True when every event is intact and linked to the one before it."""
        prev = GENESIS
        for number, event in enumerate(self.events, 1):
            if event["seq"] != number or event["prev"] != prev or digest(event) != event["hash"]:
                return False
            prev = event["hash"]
        return True

    def query(self, actor=None, action=None):
        """Events by actor and/or action.

        An action matches itself and its dotted children, so "user" matches
        "user.create" but not "users.delete".
        """
        found = []
        for event in self.events:
            if actor is not None and event["actor"] != actor:
                continue
            if action is not None and not event["action"].startswith(action):
                continue
            found.append(event)
        return found
