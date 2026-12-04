// The Terminal panel from TypeScript: a real shell in a folder of its own.
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { terminal } from './index'

test('what a command prints reaches the screen, and a closed terminal takes no keys', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-terminal-'))
  let drawn = 0
  const shell = terminal(root, 80, 24, batch => void (drawn += batch.length), 'echo viv-terminal-ok')
  try {
    const text = () => shell.lines().map(line => line.map(run => run.text).join('')).join('\n')
    const until = Date.now() + 60_000
    while (!text().includes('viv-terminal-ok') && Date.now() < until) await Bun.sleep(50)
    expect(text()).toContain('viv-terminal-ok')
    expect(drawn).toBeGreaterThan(0)
  } finally {
    shell.close()
  }
  expect(shell.press({ key: 'a', text: 'a', ctrl: false, alt: false, shift: false })).toBe(false)
  expect(shell.lines()).toEqual([])
}, 90_000)
