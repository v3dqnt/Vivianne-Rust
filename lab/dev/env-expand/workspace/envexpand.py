"""Variable expansion for config strings."""
import re

_VAR = re.compile(r"\$(\w+)|\$\{(\w+)\}")


def expand(text, env):
    """Expand $NAME and ${NAME} in `text` using the mapping `env`.

    Names missing from `env` are left as written.
    """

    def replace(match):
        name = match.group(1) or match.group(2)
        return env.get(name, match.group(0))

    return _VAR.sub(replace, text)


def expand_file(path, env):
    """Read the file at `path` and expand variables in its text."""
    with open(path, encoding="utf8") as handle:
        return expand(handle.read(), env)
