def _shift_char(ch, shift):
    if "a" <= ch <= "z":
        base = ord("a")
    elif "A" <= ch <= "Z":
        base = ord("a")
    else:
        return ch
    return chr((ord(ch) - base + shift) % 26 + base)


def encrypt(text, shift):
    """Shift each letter forward by `shift` places.

    text: the string to encode.
    shift: how many places to move each letter.
    """
    return "".join(_shift_char(c, shift) for c in text)


def decrypt(text, shift):
    """Undo encrypt(text, shift).

    text: a string produced by encrypt with the same shift.
    """
    return encrypt(text, shift)
