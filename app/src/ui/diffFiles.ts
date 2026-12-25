// What a list of changed files needs, whichever page shows it: which files start folded, a filter over the paths, the
// next and previous file, and the viewed ticks. A tick belongs to a file's diff: when the diff changes it no longer holds.

/** A short, steady fingerprint of a diff's text: the same text gives the same one in every run. */
export function fingerprint(text: string): string {
  let a = 0x811c9dc5
  let b = 0x01000193
  for (let at = 0; at < text.length; at++) {
    const code = text.charCodeAt(at)
    a = Math.imul(a ^ code, 0x01000193) >>> 0
    b = Math.imul(b ^ code, 0x811c9dc5) >>> 0
  }
  return a.toString(16).padStart(8, '0') + b.toString(16).padStart(8, '0')
}

const LOCKS = ['Cargo.lock', 'package-lock.json', 'yarn.lock', 'pnpm-lock.yaml', 'poetry.lock', 'bun.lock', 'bun.lockb', 'Gemfile.lock', 'composer.lock', 'go.sum', 'uv.lock']
const GENERATED = [/\.min\.(js|css)$/, /\.map$/, /\.snap$/, /\.pb\.go$/, /_pb2\.py$/, /\.generated\./, /(^|\/)(dist|build|vendor|node_modules|target|__generated__)\//]

/** Lock files and generated files start folded: nobody reads them line by line. */
export function startsFolded(path: string): boolean {
  const name = path.slice(path.lastIndexOf('/') + 1)
  return LOCKS.includes(name) || GENERATED.some(pattern => pattern.test(path))
}

/** Whether `path` passes a filter of words typed by a person: every word must be in the path, in any case. */
export function matchesFilter(path: string, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  const low = path.toLowerCase()
  return words.every(word => low.includes(word))
}

/** The file after (`1`) or before (`-1`) `current` in `paths`; the first or last when none is current. */
export function step(paths: readonly string[], current: string | null, by: 1 | -1): string | null {
  if (paths.length === 0) return null
  const at = current === null ? -1 : paths.indexOf(current)
  if (at < 0) return by === 1 ? paths[0]! : paths[paths.length - 1]!
  return paths[Math.min(paths.length - 1, Math.max(0, at + by))]!
}

/** A tick: the file's path, and the fingerprint of the diff that was looked at. */
export type Ticks = Record<string, string>

export const isViewed = (ticks: Ticks, path: string, now: string | undefined) => now !== undefined && ticks[path] === now

/** How many of `fingerprints`' files hold a tick for their diff as it is now. */
export function countViewed(ticks: Ticks, fingerprints: Record<string, string>): number {
  return Object.keys(fingerprints).filter(path => isViewed(ticks, path, fingerprints[path])).length
}

/** The ticks that still hold: a file whose diff changed, or left the change, loses its tick. */
export function stillHeld(ticks: Ticks, fingerprints: Record<string, string>): Ticks {
  const kept: Ticks = {}
  for (const path of Object.keys(ticks)) if (isViewed(ticks, path, fingerprints[path])) kept[path] = ticks[path]!
  return kept
}

/** `4 of 11 viewed`. */
export const viewedWords = (done: number, all: number) => `${done} of ${all} viewed`
