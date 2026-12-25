"""Headline formatting."""

SMALL_WORDS = {"a", "an", "the", "and", "but", "or", "for", "nor", "of", "in", "on", "at", "to", "by", "up"}


def title_case(text):
    """Title-case a headline, keeping small words lowercase."""
    words = text.split(" ")
    out = []
    for i, word in enumerate(words):
        if i not in (0, len(words) - 1) and word.lower() in SMALL_WORDS:
            out.append(word.lower())
        else:
            out.append(word.title())
    return " ".join(out)


def is_headline(text):
    """True when the text has at least one word."""
    return any(word for word in text.split(" "))
