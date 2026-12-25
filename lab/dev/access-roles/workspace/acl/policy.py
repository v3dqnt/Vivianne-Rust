"""Decide whether a user may act on a record."""
from .roles import ROLES, expand


def permissions(user):
    """Everything the user may do: extra grants and role permissions, minus denials."""
    perms = set(user.get("extra", []))
    for role in user.get("roles", []):
        if role in ROLES:
            perms |= expand(role)
    return perms - set(user.get("deny", []))


def can(user, action, record):
    """True when `user` may perform `action` on `record`.

    A record with no team is shared. Otherwise the user must be on the same team
    unless they hold the cross_team permission.
    """
    perms = permissions(user)
    if action not in perms:
        return False
    team = record.get("team")
    if team != user.get("team") and "cross_team" not in perms:
        return False
    return True


def reason(user, action, record):
    """Say why `can` answers as it does, for logs and support tickets."""
    if can(user, action, record):
        return "allowed"
    if action not in permissions(user):
        return "lacks " + action
    return "record belongs to another team"
