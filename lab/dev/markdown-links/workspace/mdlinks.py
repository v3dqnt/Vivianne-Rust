"""Pull inline links out of markdown text."""
import re

_LINK = re.compile(r"\[([^\]]*)\]\(([^)]*)\)")


def extract_links(text):
    """Return (label, url) for each inline markdown link in `text`, in order."""
    links = []
    for match in _LINK.finditer(text):
        label, target = match.group(1), match.group(2).strip()
        links.append((label, target))
    return links


def count_links(text):
    """Number of links found by extract_links."""
    return len(extract_links(text))


def unique_urls(text):
    """Distinct link targets in first-seen order."""
    seen = []
    for _, url in extract_links(text):
        if url not in seen:
            seen.append(url)
    return seen
