// One shell per folder, kept while its terminal is hidden. A shell that has exited makes way for a new one.
import type { terminal } from '../../bridge'

type Open = typeof terminal

export function keptShells(open: Open) {
  const kept = new Map<string, { shell: ReturnType<Open>; draw: Parameters<Open>[3] }>()
  const keep: Open = (dir, columns, lines, onUpdates, command = null) => {
    let entry = kept.get(dir)
    if (!entry || entry.shell.ended()) {
      entry?.shell.close()
      const fresh = { draw: onUpdates } as { shell: ReturnType<Open>; draw: Parameters<Open>[3] }
      fresh.shell = open(dir, columns, lines, batch => fresh.draw(batch), command)
      kept.set(dir, fresh)
      entry = fresh
    }
    const mine = entry
    mine.draw = onUpdates
    mine.shell.resize(columns, lines)
    // Hiding the terminal only stops drawing it.
    return { ...mine.shell, close: () => void (mine.draw = () => {}) }
  }
  return {
    open: keep,
    closeAll: () => {
      for (const entry of kept.values()) entry.shell.close()
      kept.clear()
    },
  }
}
