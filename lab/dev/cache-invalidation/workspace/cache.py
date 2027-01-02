class Cache:
    """An in-memory key-value cache with prefix eviction."""

    def __init__(self):
        self.data = {}

    def get(self, key):
        """The cached value, or None on a miss."""
        return self.data.get(key)

    def set(self, key, value):
        self.data[key] = value

    def delete(self, key):
        self.data.pop(key, None)

    def delete_prefix(self, prefix):
        """Drop every entry whose key starts with `prefix`."""
        for key in [k for k in self.data if k.startswith(prefix)]:
            del self.data[key]

    def __len__(self):
        return len(self.data)
