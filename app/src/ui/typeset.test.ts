// The code colours are readable on the recess of both modes, and the markdown sizes follow the rules in `typeset.ts`.
import { expect, test } from 'bun:test'
import { guess, languageOf, named, ofPath } from './lang'
import { mdMetrics, syntaxFor } from './typeset'

function luminance(hex: string) {
  const [r, g, b] = [1, 3, 5].map(at => parseInt(hex.slice(at, at + 2), 16) / 255).map(v => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
}
const ratio = (a: string, b: string) => {
  const [x, y] = [luminance(a), luminance(b)]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

test('every code colour holds 4.5:1 on the darkest recess a mode draws', () => {
  // The recess of the default dark theme and of a white one, at the strongest contrast setting.
  for (const [dark, recess] of [[true, '#1d1d1d'], [true, '#2a2a2a'], [false, '#f1f1f1'], [false, '#e6e6e6']] as const) {
    for (const [name, colour] of Object.entries(syntaxFor(dark))) {
      expect(ratio(colour, recess), `${dark ? 'dark' : 'light'} ${name} on ${recess}`).toBeGreaterThanOrEqual(4.5)
    }
  }
})

test('a reply reads on a 1.6 line, its headings step down and never pass twice the body', () => {
  const m = mdMetrics({ narrow: false, scale: 1, compact: false })
  expect(m.mdTextSize).toBe(14.5)
  expect(m.mdLineHeight).toBe(22)
  const heads = m.mdHeadingSizes!
  expect([...heads].sort((a, b) => b - a)).toEqual(heads)
  expect(heads[0]!).toBeLessThanOrEqual(30)
  // A heading's line is never tighter than 1.25 of its size, and a body's gap is not more than a line.
  heads.forEach((size, at) => expect(m.mdHeadingLineHeights![at]! / size).toBeGreaterThanOrEqual(1.25))
  expect(m.mdBlockGap!).toBeLessThanOrEqual(m.mdLineHeight!)
  // A narrow window and a compact one give a little back; bigger interface text grows all of it together.
  expect(mdMetrics({ narrow: true, scale: 1, compact: false }).mdTextSize!).toBeLessThan(14.5)
  expect(mdMetrics({ narrow: false, scale: 1, compact: true }).mdBlockGap!).toBeLessThan(m.mdBlockGap!)
  expect(mdMetrics({ narrow: false, scale: 1.25, compact: false }).mdTextSize).toBe(18.125)
})

test('a language comes from what was said, then the file, then the code', () => {
  expect(named('```ts title=a.ts'.slice(3))).toBe('typescript')
  expect(named('{.rust}')).toBe('rust')
  expect(named('sh')).toBe('bash')
  expect(named('text')).toBeUndefined()
  expect(named(undefined)).toBeUndefined()
  expect(ofPath('crates/core/src/lib.rs')).toBe('rust')
  expect(ofPath('Makefile')).toBeUndefined()
  expect(languageOf('fn main() {}', 'python').id).toBe('python')
  expect(languageOf('x', undefined, 'a/b.tsx').id).toBe('tsx')
  expect(languageOf('fn main() {}').label).toBe('Rust')
  expect(languageOf('hello there').label).toBe('Text')
})

test('code with no name is guessed only where it is clear', () => {
  expect(guess('{"a": 1}')).toBe('json')
  expect(guess('#!/usr/bin/env bash\necho hi')).toBe('bash')
  expect(guess('$ cargo test --workspace')).toBe('bash')
  expect(guess('Get-ChildItem -Recurse | Select-Object Name')).toBe('powershell')
  expect(guess('pub fn run(x: u32) -> u32 {\n    x\n}')).toBe('rust')
  expect(guess('def run(x):\n    return x')).toBe('python')
  expect(guess('const a = (x: number) => x')).toBe('typescript')
  expect(guess('const a = (x) => x')).toBe('javascript')
  expect(guess('SELECT id FROM users')).toBe('sql')
  expect(guess('diff --git a/a b/a\n@@ -1 +1 @@')).toBe('diff')
  expect(guess('[package]\nname = "a"')).toBe('toml')
  expect(guess('some words in a row')).toBeUndefined()
  expect(guess('')).toBeUndefined()
})
