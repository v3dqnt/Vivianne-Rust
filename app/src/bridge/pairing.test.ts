// The Pair page from TypeScript, in a home of its own. No connection is started.
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { pairing } from './index'

test('a folder that is not paired offers pairing, and pairing needs a code', async () => {
  const page = pairing(mkdtempSync(join(tmpdir(), 'viv-pair-')))
  const first = await page.read()
  expect([first.paired, first.connected, first.status]).toEqual([false, false, 'Not connected'])
  const refused = await page.pair('Test', '  ')
  expect(refused.paired).toBe(false)
  expect(refused.problem).toContain('pairing code')
})
