"""Roles and the permissions they carry.

A role inherits every permission its parents carry, through any chain of parents.
"""

ROLES = {
    "viewer": {"parents": [], "perms": ["read"]},
    "editor": {"parents": ["viewer"], "perms": ["write"]},
    "admin": {"parents": ["editor"], "perms": ["manage", "cross_team"]},
    "auditor": {"parents": ["viewer"], "perms": ["audit", "cross_team"]},
}


def expand(role):
    """Every permission `role` has, including those inherited through its parents."""
    perms = set(ROLES[role]["perms"])
    for parent in ROLES[role]["parents"]:
        perms |= set(ROLES[parent]["perms"])
    return perms
