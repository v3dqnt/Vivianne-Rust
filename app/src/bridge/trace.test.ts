// The Trace page, frame times and the dev server from TypeScript. Nothing is started.
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { devServer, performanceLog, trace } from './index'

test('a conversation never saved has an empty trace', async () => {
  const page = trace('no-such-thread')
  await page.refresh(false)
  const view = page.view({ folded: [], calls: true, search: '', selected: null })
  expect([view.records, view.rows, view.problem]).toEqual([0, [], null])
  expect(page.detail(0)).toBeNull()
})

test('frame times add up, and one frame alone does not', () => {
  const summary = performanceLog.summarise([8, 8, 8, 40])!
  expect([summary.worstMs, summary.averageMs, summary.within60]).toEqual([40, 16, 0.75])
  expect(performanceLog.summarise([8])).toBeNull()
})

test('only a folder with a script has a dev server', () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-dev-'))
  expect(devServer.state(root)).toBeNull()
  expect(() => devServer.toggle(root)).toThrow('no dev server')
  writeFileSync(join(root, 'package.json'), '{"scripts":{"start":"x"}}')
  expect(devServer.state(root)).toEqual({ command: 'npm start', state: 'stopped' })
})
