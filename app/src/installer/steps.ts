// What installing and removing do, in order. The pages only show what these report.
import { copyFileSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { listing, unpack } from './payload'
import * as system from './system'

export interface Options {
  /** Where Vivianne goes. */
  dir: string
  desktop: boolean
  path: boolean
}

export interface Progress {
  /** What is happening, in words. */
  label: string
  /** 0 to 1. */
  fraction: number
}

/** Where a person's install goes unless they choose. */
export const defaultDir = () => join(process.env.LOCALAPPDATA ?? join(homedir(), 'AppData', 'Local'), 'Programs', 'Vivianne')

/** How much room the files take, unpacked. */
export const sizeOf = (payload: Uint8Array) => listing(payload).reduce((sum, file) => sum + file.size, 0)

/** Whether a file Vivianne would replace is in use: Windows will not overwrite a running program. */
export function inUse(dir: string): string | null {
  for (const name of ['vivianne.exe', 'viv.exe', join('native', 'vivianne.node')]) {
    const file = join(dir, name)
    if (!existsSync(file)) continue
    try {
      const probe = `${file}.probe`
      // A running program's file cannot be renamed; a free one can, and goes straight back.
      renameSync(file, probe)
      renameSync(probe, file)
    } catch {
      return name
    }
  }
  return null
}

/** Lets the window draw between steps: the work is one thread's, and a long step would freeze the animation. */
const breathe = () => new Promise<void>(resolve => setTimeout(resolve, 0))

export async function install(payload: Uint8Array, version: string, options: Options, report: (progress: Progress) => void, self: string) {
  const { dir } = options
  mkdirSync(dir, { recursive: true })
  report({ label: 'Copying files', fraction: 0 })
  await unpack(payload, dir, async (path, done, total) => {
    report({ label: path, fraction: (done / total) * 0.85 })
    await breathe()
  })
  report({ label: 'Making the shortcuts', fraction: 0.88 })
  await breathe()
  // Removing is this same program, kept beside the app.
  copyFileSync(self, join(dir, 'uninstall.exe'))
  system.makeShortcut(system.shortcuts.start(), join(dir, 'vivianne.exe'))
  if (options.desktop) system.makeShortcut(system.shortcuts.desktop(), join(dir, 'vivianne.exe'))
  report({ label: 'Registering Vivianne', fraction: 0.94 })
  system.registerApp(dir, version, sizeOf(payload))
  system.registerLink(dir)
  if (options.path) system.addToPath(dir)
  report({ label: 'Done', fraction: 1 })
}

/** Takes away what `install` put there. `settings` also deletes `~/.viv`: threads, keys and settings. */
export async function uninstall(dir: string, settings: boolean, report: (progress: Progress) => void) {
  report({ label: 'Removing the shortcuts', fraction: 0.1 })
  system.removeShortcut(system.shortcuts.start())
  system.removeShortcut(system.shortcuts.desktop())
  system.removeFromPath(dir)
  system.unregisterLink()
  system.unregisterApp()
  report({ label: 'Removing the files', fraction: 0.4 })
  await breathe()
  for (const name of ['vivianne.exe', 'viv.exe', 'native']) rmSync(join(dir, name), { recursive: true, force: true })
  if (settings) {
    report({ label: 'Removing your settings and threads', fraction: 0.8 })
    rmSync(process.env.VIV_HOME ?? join(homedir(), '.viv'), { recursive: true, force: true })
  }
  // This program is running from `uninstall.exe`, which Windows will not let it delete: a command waits for it to end.
  const left = existsSync(dir) && readdirSync(dir).every(name => name === 'uninstall.exe')
  if (left) {
    Bun.spawn(['powershell.exe', '-NoProfile', '-Command', `Start-Sleep 3; Remove-Item -LiteralPath '${dir.replaceAll("'", "''")}' -Recurse -Force`], { stdio: ['ignore', 'ignore', 'ignore'] }).unref()
  }
  report({ label: 'Done', fraction: 1 })
}
