// What the installer leaves running behind it, started for real from a program that ends at once.
import { expect, test } from 'bun:test'
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { appStart, removeLater, removeQuietly } from './handoff'

test('the app is started on its own, without the installer\'s own settings', () => {
  const { command, options } = appStart('C:/x', { PATH: 'p', VIV_APP_ROOT: 'scratch', NAPI_RS_NATIVE_LIBRARY_PATH: 'gone' })
  expect(command[0]).toBe(join('C:/x', 'vivianne.exe'))
  expect(options.detached).toBe(true)
  expect(options.env).toEqual({ PATH: 'p' })
})

test.if(process.platform === 'win32')('a folder is deleted after the program that asked has ended, whatever its name', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-later-'))
  const dir = join(root, "it's here")
  mkdirSync(dir)
  writeFileSync(join(dir, 'file'), 'x')
  const script = join(root, 'ask.ts')
  writeFileSync(script, `import { removeLater } from ${JSON.stringify(join(import.meta.dir, 'handoff.ts'))}
const later = removeLater(${JSON.stringify(dir)})
Bun.spawn(later.command, later.options).unref()
process.exit(0)`)
  await Bun.spawn([process.execPath, script]).exited
  for (let at = 0; at < 100 && existsSync(dir); at++) await Bun.sleep(100)
  expect(existsSync(dir)).toBe(false)
  rmSync(root, { recursive: true, force: true })
}, 20_000)

test('removing with no window deletes no settings', async () => {
  const asked: boolean[] = []
  await removeQuietly(async (_dir, settings) => void asked.push(settings), 'C:/x')
  expect(asked).toEqual([false])
})

test('a quote in a path cannot end the command', () => {
  expect(removeLater("C:/a'; calc; '").command.at(-1)).toContain("'C:/a''; calc; '''")
})
