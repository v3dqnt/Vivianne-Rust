"""Extra permissions and denials for one user.

The user record passed in is never changed; each helper returns a copy.
"""


def grant(user, perm):
    """Return a copy of `user` that also holds `perm`.

    Extra permissions sit on top of whatever the roles give.
    """
    updated = dict(user)
    updated["extra"] = sorted(set(user.get("extra", [])) | {perm})
    return updated


def deny(user, perm):
    """Return a copy of `user` that is refused `perm`, whatever their roles give."""
    updated = dict(user)
    updated["deny"] = sorted(set(user.get("deny", [])) | {perm})
    return updated
