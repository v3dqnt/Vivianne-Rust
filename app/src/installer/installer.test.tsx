// The installer: its payload, its pages, and its steps against a throwaway folder.
import { expect, test } from 'bun:test'
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../ui/harness'
import { Installer, type Setup } from './Installer'
import { listing, pack, unpack } from './payload'

const bytes = (text: string) => new TextEncoder().encode(text)
const sample = pack([
  { path: 'vivianne.exe', bytes: bytes('exe'.repeat(1000)) },
  { path: 'native/vivianne.node', bytes: bytes('node') },
])

test('a payload unpacks to the files it was packed from, and says how far it is', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'viv-payload-'))
  const heard: number[] = []
  await unpack(sample, dir, (_path, done, total) => void heard.push(done / total))
  expect(readFileSync(join(dir, 'native', 'vivianne.node'), 'utf8')).toBe('node')
  expect(readFileSync(join(dir, 'vivianne.exe'), 'utf8').length).toBe(3000)
  expect(heard.at(-1)).toBe(1)
  expect(listing(sample).map(file => file.path)).toEqual(['vivianne.exe', 'native/vivianne.node'])
  rmSync(dir, { recursive: true, force: true })
})

test('a payload cannot write outside its folder', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'viv-payload-'))
  const evil = pack([{ path: '../escape.txt', bytes: bytes('x') }])
  await expect(unpack(evil, dir)).rejects.toThrow('outside its folder')
  expect(existsSync(join(dir, '..', 'escape.txt'))).toBe(false)
  rmSync(dir, { recursive: true, force: true })
})

function setup(over: Partial<Setup> = {}): Setup {
  return { mode: 'install', version: '1.2.3', payload: sample, self: process.execPath, found: null, open: () => {}, uninstall: async () => {}, close: () => {}, ...over }
}

test('the pages: welcome, then options and back', async () => {
  const screen = await mount(<Installer setup={setup()} />, 780, 470)
  await screen.until(() => screen.said().includes('Welcome to Vivianne'))
  expect(screen.said()).toContain('Version 1.2.3')
  screen.window.getByTestId('options').click()
  await screen.until(() => screen.said().includes('Install folder'))
  expect(screen.said()).toContain('Use viv in terminals')
  screen.window.getByTestId('back').click()
  await screen.until(() => screen.said().includes('Welcome to Vivianne'))
  screen.unmount()
})

test('removing says what it keeps', async () => {
  const screen = await mount(<Installer setup={setup({ mode: 'remove', found: 'C:/x/Vivianne' })} />, 780, 470)
  await screen.until(() => screen.said().includes('Remove Vivianne'))
  expect(screen.said()).toContain('settings and threads')
  screen.unmount()
})

// Uninstalling once deleted the person's threads unless they noticed a switch that was already on.
test.each([[false], [true]])('removing deletes settings and threads only when switched on: %p', async ask => {
  const asked: boolean[] = []
  const found = mkdtempSync(join(tmpdir(), 'viv-remove-'))
  const screen = await mount(<Installer setup={setup({ mode: 'remove', found, uninstall: async (_dir, settings) => void asked.push(settings) })} />, 780, 470)
  await screen.until(() => screen.said().includes('Remove Vivianne'))
  if (ask) screen.window.getByTestId('delete-settings').click()
  screen.window.getByTestId('go').click()
  await screen.until(() => asked.length === 1)
  expect(asked).toEqual([ask])
  screen.unmount()
  rmSync(found, { recursive: true, force: true })
})
