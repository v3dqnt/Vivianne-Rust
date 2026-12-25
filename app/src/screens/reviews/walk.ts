// The walkthrough of a pull request: its files grouped by the part of the project they are in, and the issues its
// description says it closes. Both are read from text a stranger wrote, so they only ever name things in this repository.

interface Changed {
  name: string
  added: number
  removed: number
}

export interface Area<F extends Changed> {
  /** `crates/host`, `app/src`, or `top level` for files at the root. */
  name: string
  files: F[]
  added: number
  removed: number
}

/** The part of the project a file is in: its first two folders (or its one folder). */
export function areaOf(path: string): string {
  const parts = path.split('/')
  if (parts.length === 1) return 'top level'
  return parts.length === 2 ? parts[0]! : `${parts[0]}/${parts[1]}`
}

/** Files grouped by area, the biggest change first. */
export function areas<F extends Changed>(files: readonly F[]): Area<F>[] {
  const by = new Map<string, Area<F>>()
  for (const file of files) {
    const name = areaOf(file.name)
    const area = by.get(name) ?? { name, files: [], added: 0, removed: 0 }
    area.files.push(file)
    area.added += file.added
    area.removed += file.removed
    by.set(name, area)
  }
  return [...by.values()].sort((a, b) => b.added + b.removed - (a.added + a.removed) || a.name.localeCompare(b.name))
}

/** Issue numbers a description says it closes (`Closes #12`, `fixes: #3`), in this repository only. */
export function linkedIssues(body: string): number[] {
  const found: number[] = []
  for (const match of body.matchAll(/\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s*:?\s+#(\d{1,7})\b/gi)) {
    const number = Number(match[1])
    if (number > 0 && !found.includes(number)) found.push(number)
    if (found.length === 5) break
  }
  return found
}
