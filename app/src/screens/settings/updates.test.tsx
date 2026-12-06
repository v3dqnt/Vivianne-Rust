// Settings, Updates: check, download and open the installer, with the host's answers stood in for.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { UpdateStatus } from '../../bridge/types/settings'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

const base: UpdateStatus = { state: 'idle', current: '0.0.1', latest: '', notes: '', date: '', downloaded: 0, total: 0, file: '', message: '' }

test('an update is checked, downloaded, then handed to the installer, one press at a time', async () => {
  let now: UpdateStatus = base
  let opened = 0
  const updates = {
    status: () => now,
    check: async () => (now = { ...base, state: 'available', latest: '0.2.0', notes: 'Faster starts.' }),
    download: async () => (now = { ...now, state: 'ready', file: 'Vivianne-setup.exe' }),
    openInstaller: () => void opened++,
  }
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-upd-'))} api={{ ...backend, updates }} at="updates" />, 1100, 900)
  await screen.shows('Not checked yet.')
  await screen.press('update-check')
  await screen.shows('Version 0.2.0 is available.')
  await screen.shows('Faster starts.')
  await screen.press('update-download')
  await screen.shows('signature checked')
  expect(opened).toBe(0)
  await screen.press('update-install')
  await screen.until(() => opened === 1)
  screen.unmount()
}, 120_000)

test('a failed check says why and can be tried again', async () => {
  const updates = {
    status: () => ({ ...base, state: 'failed' as const, message: 'No answer from the update server.' }),
    check: async () => base,
    download: async () => base,
    openInstaller: () => {},
  }
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-upd-'))} api={{ ...backend, updates }} at="updates" />, 1100, 900)
  await screen.shows('No answer from the update server.')
  await screen.shows('Check for updates')
  screen.unmount()
}, 120_000)
