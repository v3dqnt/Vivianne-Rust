// Where a finding goes on a diff: under its line when the diff shows that line, under its file's header when the file
// is in the change but the line is not on screen, and in a general list otherwise. A finding is never dropped.
import { diffLines } from './diffLines'

export interface Pointing {
  path?: string | null
  line?: number | null
}

export interface Placed<F> {
  finding: F
  /** Its place in the list the review gave, so a page can name it. */
  index: number
}

export interface Placement<F> {
  /** By `path:line`. */
  onLine: Map<string, Placed<F>[]>
  /** By path. */
  onFile: Map<string, Placed<F>[]>
  general: Placed<F>[]
}

/** The lines of the new file a patch shows, by path. */
export function visibleLines(patch: string): Map<string, Set<number>> {
  const out = new Map<string, Set<number>>()
  let path = ''
  for (const line of diffLines(patch)) {
    if (line.kind === 'file') out.set((path = line.text), new Set())
    else if (line.now !== undefined) out.get(path)?.add(line.now)
  }
  return out
}

/** The file of `files` that `path` names: the same path, else the only file that ends with it. */
export function fileFor(path: string, files: readonly string[]): string | null {
  if (files.includes(path)) return path
  const ends = files.filter(file => file.endsWith(`/${path}`))
  return ends.length === 1 ? ends[0]! : null
}

export function placeFindings<F extends Pointing>(findings: readonly F[], files: readonly string[], lines: (path: string) => Set<number> | undefined): Placement<F> {
  const placement: Placement<F> = { onLine: new Map(), onFile: new Map(), general: [] }
  const add = <K,>(map: Map<K, Placed<F>[]>, key: K, placed: Placed<F>) => map.set(key, [...(map.get(key) ?? []), placed])
  findings.forEach((finding, index) => {
    const path = finding.path ? fileFor(finding.path, files) : null
    if (!path) return void placement.general.push({ finding, index })
    if (finding.line && lines(path)?.has(finding.line)) return void add(placement.onLine, `${path}:${finding.line}`, { finding, index })
    add(placement.onFile, path, { finding, index })
  })
  return placement
}

export const SEVERITIES = ['High', 'Medium', 'Low', 'Unsorted'] as const
