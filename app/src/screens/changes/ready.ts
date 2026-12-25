// "Ready to commit?": a short list of what to look at before committing. It warns and never blocks: the commit
// button stays as it is. A secret is named by where it is and what it looks like, never by its value.
import type { Found, Inspect, WorkFile } from '../../bridge'
import { findingId } from '../../ui/findings'

export interface Heads {
  /** Files in conflict. */
  conflicts: number
  /** Findings of High or Medium severity that are not dismissed and still stand. */
  serious: number
  unviewed: number
  debug: Inspect['scan']['debug']
  secrets: Inspect['scan']['secrets']
  more: boolean
}

/** The reviewed files whose diff is no longer the one the reviewer saw: edited since, or no longer changed. Held against
 * the fingerprints read last (one mechanism for this and for the viewed ticks); until they are read, what Rust said. */
export function outOfDate(pane: { outOfDate: string[]; reviewed?: Record<string, string> } | null, inspect: Inspect | null): string[] {
  if (!pane) return []
  if (!inspect || !pane.reviewed) return pane.outOfDate
  return Object.keys(pane.reviewed).filter(path => inspect.marks[path] !== pane.reviewed![path])
}

/** Whether a finding still stands: not dismissed, and its file unchanged since it was found. */
export function standing(found: Found | null, dismissed: readonly string[], editedSince: readonly string[]): { id: string; at: number }[] {
  if (!found) return []
  return found.findings
    .map((finding, at) => ({ id: findingId(finding), at, path: finding.path ?? null, severity: finding.severity }))
    .filter(entry => !dismissed.includes(entry.id) && !(entry.path && editedSince.includes(entry.path)))
}

export function heads(input: {
  work: readonly Pick<WorkFile, 'path' | 'mark'>[]
  found: Found | null
  dismissed: readonly string[]
  /** The reviewed files edited since. */
  outOfDate: readonly string[]
  viewed: (path: string) => boolean
  inspect: Inspect | null
}): Heads {
  const { work, found, dismissed, outOfDate: stale, viewed, inspect } = input
  const standingAt = new Set(standing(found, dismissed, stale).map(entry => entry.at))
  const serious = (found?.findings ?? []).filter((finding, at) => standingAt.has(at) && (finding.severity === 'High' || finding.severity === 'Medium')).length
  return {
    conflicts: work.filter(file => file.mark === 'U').length,
    serious,
    unviewed: work.filter(file => !viewed(file.path)).length,
    debug: inspect?.scan.debug ?? [],
    secrets: inspect?.scan.secrets ?? [],
    more: inspect?.scan.more ?? false,
  }
}

const n = (count: number, one: string, many: string) => (count === 1 ? `1 ${one}` : `${count} ${many}`)

export interface Line {
  id: 'conflicts' | 'serious' | 'unviewed' | 'debug' | 'secrets'
  /** The words. */
  text: string
  /** Where, for the list under it: `path:line, what it looks like`. */
  where: string[]
  /** A warning the person should read first. */
  warn: boolean
}

/** The lines of the strip. Empty when nothing stands in the way. */
export function lines(h: Heads, reviewed: boolean): Line[] {
  const out: Line[] = []
  if (h.conflicts > 0) out.push({ id: 'conflicts', text: `${n(h.conflicts, 'file is', 'files are')} in conflict`, where: [], warn: true })
  if (h.secrets.length > 0) out.push({ id: 'secrets', text: `${n(h.secrets.length, 'place', 'places')} look${h.secrets.length === 1 ? 's' : ''} like a secret${h.more ? ' (and more)' : ''}`, where: h.secrets.map(s => `${s.path}:${s.line}, ${s.kind}`), warn: true })
  if (h.serious > 0) out.push({ id: 'serious', text: `${n(h.serious, 'serious finding', 'serious findings')} still open`, where: [], warn: true })
  if (h.debug.length > 0) out.push({ id: 'debug', text: `${n(h.debug.length, 'line', 'lines')} of debugging left behind${h.more ? ' (and more)' : ''}`, where: h.debug.map(s => `${s.path}:${s.line}, ${s.kind}`), warn: false })
  if (h.unviewed > 0) out.push({ id: 'unviewed', text: `${n(h.unviewed, 'file', 'files')} not viewed`, where: [], warn: false })
  if (!reviewed && out.length === 0) return []
  return out
}
