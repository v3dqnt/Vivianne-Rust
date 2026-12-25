def _substitution_cost(x, y):
    if x == y:
        return 0
    return 2


def _min3(x, y, z):
    return min(x, y, z)


def levenshtein(a, b, limit=None):
    """Edit distance between strings a and b: insertions, deletions and
    substitutions each count as one edit."""
    prev = list(range(len(b) + 1))
    for i in range(1, len(a) + 1):
        cur = [i]
        for j in range(1, len(b) + 1):
            cost = _substitution_cost(a[i - 1], b[j - 1])
            cur.append(_min3(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + cost))
        prev = cur
    return prev[-1]
