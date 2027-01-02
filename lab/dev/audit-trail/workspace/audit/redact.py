"""Mask secret values before an audit event is stored."""

SECRET_KEYS = {"password", "token", "api_key", "secret"}
MASK = "***"


def redact(details):
    """Return a copy of `details` with secret values masked, at any depth."""
    if isinstance(details, dict):
        out = {}
        for key, value in details.items():
            if key in SECRET_KEYS:
                out[key] = MASK
            elif isinstance(value, dict):
                out[key] = redact(value)
            else:
                out[key] = value
        return out
    return details
