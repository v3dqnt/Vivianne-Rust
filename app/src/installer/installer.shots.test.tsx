// Pictures of the installer's pages, written only when VIV_SHOTS names a folder.
import { test } from 'bun:test'
import { join } from 'node:path'
import { mount } from '../ui/harness'
import { Installer, type Setup } from './Installer'
import { pack } from './payload'

const setup: Setup = { mode: 'install', version: '0.0.1', payload: pack([{ path: 'a', bytes: new Uint8Array(10) }]), self: process.execPath, found: null, open: () => {}, close: () => {} }
const dir = process.env.VIV_SHOTS

test.skipIf(!dir)('installer pages', async () => {
  const screen = await mount(<Installer setup={setup} />, 780, 470)
  await screen.until(() => screen.said().includes('Welcome to Vivianne'))
  await Bun.sleep(300)
  await screen.window.screenshot({ path: join(dir!, 'setup-welcome.png') })
  screen.window.getByTestId('options').click()
  await screen.until(() => screen.said().includes('Install folder'))
  await Bun.sleep(200)
  await screen.window.screenshot({ path: join(dir!, 'setup-options.png') })
  screen.unmount()
})
