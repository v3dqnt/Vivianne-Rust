// Settings, Diagnostics and the profile, from TypeScript, in the run's own home. Sharing stays off, so nothing is sent.
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { diagnostics, profile } from './index'

test('sharing is off, and a report is saved here and not uploaded', async () => {
  expect((await diagnostics.sharing()).share).toBe(false)
  expect(diagnostics.send('  ', false)).rejects.toThrow('Write a few words')
  expect(await diagnostics.send('The window flickered.', false)).toContain('Not uploaded')
  await diagnostics.clear()
  expect((await diagnostics.recorded()).events).toBe(0)
})

test('the profile name is kept, and a file that is no picture is refused', () => {
  profile.setName('  Ada Lovelace ')
  expect(profile.page().name).toBe('Ada Lovelace')
  expect(profile.page().initials).toBe('AL')
  const file = join(mkdtempSync(join(tmpdir(), 'viv-picture-')), 'notes.txt')
  writeFileSync(file, 'x')
  expect(() => profile.check('avatar', file)).toThrow('A picture is a')
})
