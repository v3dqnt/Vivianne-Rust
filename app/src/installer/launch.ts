// What the compiled installer starts at. It carries the files as `payload.bin` and needs two of them, the window library
// and Vivianne's add-on (for the theme and fonts), unpacked to a folder of its own before anything draws. `--uninstall`
// is how Settings, Apps removes Vivianne (`--quiet` with no window).
import { spawn } from 'bun'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import payloadFile from '../../../installer/stage/payload.bin' with { type: 'file' }
import { unpack } from './payload'
import { installedAt } from './system'
import { uninstall } from './steps'

declare const SETUP_VERSION: string
const removing = process.argv.includes('--uninstall')
const quiet = process.argv.includes('--quiet')
const payload = new Uint8Array(await Bun.file(payloadFile).arrayBuffer())
const found = installedAt()

if (removing && quiet) {
  await uninstall(found ?? dirname(process.execPath), false, () => {})
  process.exit(0)
}

const scratch = join(tmpdir(), `vivianne-setup-${process.pid}`)
await unpack(payload, scratch, undefined, path => path === 'native/vivianne.node' || path === 'native/gpuix-native.win32-x64-msvc.node')
process.env.VIV_APP_ROOT = scratch
process.env.NAPI_RS_NATIVE_LIBRARY_PATH = join(scratch, 'native', 'gpuix-native.win32-x64-msvc.node')
// The two files stay loaded while the window is open, so they go once it has closed.
process.on('exit', () => {
  try {
    spawn(['powershell.exe', '-NoProfile', '-Command', `Start-Sleep 4; Remove-Item -LiteralPath '${scratch}' -Recurse -Force`], { stdio: ['ignore', 'ignore', 'ignore'], windowsHide: true }).unref()
  } catch {
    // the system's temp folder is cleared in time
  }
})

const { open } = await import('./main')
open({
  mode: removing ? 'remove' : 'install',
  version: SETUP_VERSION,
  payload,
  self: process.execPath,
  found: removing ? (found ?? dirname(process.execPath)) : found,
  open: dir => {
    spawn([join(dir, 'vivianne.exe')], { stdio: ['ignore', 'ignore', 'ignore'] }).unref()
    process.exit(0)
  },
  close: () => process.exit(0),
})
