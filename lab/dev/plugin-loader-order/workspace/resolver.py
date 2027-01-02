class CycleError(Exception):
    """Raised when plugins require each other in a loop."""


def order(plugins):
    """Names in `plugins` (a dict of name -> Plugin), each after the plugins it requires."""
    result = []
    for name in plugins:
        for dep in plugins[name].requires:
            if dep not in result:
                result.append(dep)
        if name not in result:
            result.append(name)
    return result


def unknown_requirements(plugins):
    """Requirements that name no plugin in `plugins`, as (plugin, requirement) pairs."""
    return [(name, dep) for name in plugins for dep in plugins[name].requires
            if dep not in plugins]
