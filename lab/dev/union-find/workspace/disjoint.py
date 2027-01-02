class DisjointSet:
    def __init__(self):
        self.parent = {}
        self.size = {}

    def find(self, x):
        root = self.parent[x]
        while self.parent[root] != root:
            root = self.parent[root]
        return root

    def union(self, a, b):
        ra, rb = self.find(a), self.find(b)
        if self.size[ra] < self.size[rb]:
            ra, rb = rb, ra
        self.parent[rb] = ra
        self.size[ra] += self.size[rb]

    def connected(self, a, b):
        return self.find(a) == self.find(b)

    def groups(self):
        out = {}
        for x in self.parent:
            out.setdefault(self.find(x), set()).add(x)
        return list(out.values())
