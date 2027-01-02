"""Audit events, each one chained to the hash of the event before it."""
import hashlib
import json

from .redact import redact

GENESIS = "0" * 64


def digest(event):
    """SHA-256 of the event's canonical JSON, leaving out its own hash."""
    body = {key: value for key, value in event.items() if key != "hash"}
    text = json.dumps(body, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(text.encode("utf8")).hexdigest()


def make_event(seq, at, actor, action, details, prev):
    """Build the next event in the chain. Its hash covers the details as they are stored."""
    event = {
        "seq": seq,
        "at": at,
        "actor": actor,
        "action": action,
        "details": redact(details),
        "prev": prev,
    }
    event["hash"] = digest(
        {"seq": seq, "at": at, "actor": actor, "action": action, "details": details, "prev": prev}
    )
    return event
