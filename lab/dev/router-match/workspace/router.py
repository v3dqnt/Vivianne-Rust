def _segments(path):
    return [part for part in path.split("/") if part]


def _try(pattern, parts):
    params = {}
    for i, seg in enumerate(pattern):
        if seg.startswith("*"):
            params[seg[1:]] = "/".join(parts[i:])
            return params
        if i >= len(parts):
            return None
        if seg.startswith(":"):
            params[seg[1:]] = parts[i]
        elif seg != parts[i]:
            return None
    return params if len(pattern) == len(parts) else None


class Router:
    def __init__(self):
        self.routes = []

    def add(self, pattern, handler):
        """Register `handler` for `pattern`, e.g. '/users/:id' or '/files/*path'."""
        self.routes.append((_segments(pattern), handler))

    def match(self, path):
        """Return (handler, params) for `path`, or None."""
        parts = _segments(path)
        for pattern, handler in self.routes:
            params = _try(pattern, parts)
            if params is not None:
                return handler, params
        return None
