// What a Windows install touches outside its own folder, all of it for the one person (HKCU, their Start menu): shortcuts,
// the entry in Settings, Apps, the `vivianne://` link, and `viv` on their PATH. Each undoes what it did.
import { existsSync, rmSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { ensureDir } from './payload'

const APP_KEY = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Vivianne'
const LINK_KEY = 'HKCU\\Software\\Classes\\vivianne'

function powershell(script: string) {
  const done = Bun.spawnSync(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', script], { stdout: 'pipe', stderr: 'pipe', windowsHide: true })
  if (done.exitCode !== 0) throw new Error(done.stderr.toString().trim() || `powershell exited ${done.exitCode}`)
  return done.stdout.toString().trim()
}
function reg(...args: string[]) {
  const done = Bun.spawnSync(['reg.exe', ...args], { stdout: 'pipe', stderr: 'pipe', windowsHide: true })
  return done.exitCode === 0
}
/** A PowerShell string literal. */
const quote = (text: string) => `'${text.replaceAll("'", "''")}'`

export const shortcuts = {
  start: () => join(process.env.APPDATA ?? '', 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'Vivianne.lnk'),
  desktop: () => join(process.env.USERPROFILE ?? '', 'Desktop', 'Vivianne.lnk'),
}

export function makeShortcut(link: string, target: string) {
  ensureDir(dirname(link))
  powershell(`$s=(New-Object -ComObject WScript.Shell).CreateShortcut(${quote(link)}); $s.TargetPath=${quote(target)}; $s.WorkingDirectory=${quote(process.env.USERPROFILE ?? '')}; $s.Save()`)
}
export function removeShortcut(link: string) {
  rmSync(link, { force: true })
}

/** The entry that lists Vivianne in Settings, Apps, and removes it from there. */
export function registerApp(dir: string, version: string, size: number) {
  const uninstall = `"${join(dir, 'uninstall.exe')}" --uninstall`
  const set = (name: string, type: string, value: string) => reg('add', APP_KEY, '/v', name, '/t', type, '/d', value, '/f')
  set('DisplayName', 'REG_SZ', 'Vivianne')
  set('DisplayVersion', 'REG_SZ', version)
  set('Publisher', 'REG_SZ', 'Vivianne')
  set('InstallLocation', 'REG_SZ', dir)
  set('DisplayIcon', 'REG_SZ', join(dir, 'vivianne.exe'))
  set('UninstallString', 'REG_SZ', uninstall)
  set('QuietUninstallString', 'REG_SZ', `${uninstall} --quiet`)
  set('EstimatedSize', 'REG_DWORD', String(Math.round(size / 1024)))
  set('NoModify', 'REG_DWORD', '1')
  set('NoRepair', 'REG_DWORD', '1')
}
export const unregisterApp = () => reg('delete', APP_KEY, '/f')

/** `vivianne://join?...`, the link the website opens for an invitation. */
export function registerLink(dir: string) {
  reg('add', LINK_KEY, '/ve', '/d', 'URL:Vivianne', '/f')
  reg('add', LINK_KEY, '/v', 'URL Protocol', '/d', '', '/f')
  reg('add', `${LINK_KEY}\\shell\\open\\command`, '/ve', '/d', `"${join(dir, 'vivianne.exe')}" "%1"`, '/f')
}
export const unregisterLink = () => reg('delete', LINK_KEY, '/f')

/** The person's own PATH, read and written through .NET so that open terminals are told. */
const userPath = () => powershell("[Environment]::GetEnvironmentVariable('Path','User')")
const setUserPath = (value: string) => powershell(`[Environment]::SetEnvironmentVariable('Path',${quote(value)},'User')`)
const parts = (path: string) => path.split(';').filter(Boolean)

export function addToPath(dir: string) {
  const now = parts(userPath())
  if (!now.some(part => part.toLowerCase() === dir.toLowerCase())) setUserPath([...now, dir].join(';'))
}
export function removeFromPath(dir: string) {
  const now = parts(userPath())
  const next = now.filter(part => part.toLowerCase() !== dir.toLowerCase())
  if (next.length !== now.length) setUserPath(next.join(';'))
}

/** The folder a person's install is in, if one is listed. */
export function installedAt(): string | null {
  const done = Bun.spawnSync(['reg.exe', 'query', APP_KEY, '/v', 'InstallLocation'], { stdout: 'pipe', stderr: 'pipe', windowsHide: true })
  if (done.exitCode !== 0) return null
  const found = /InstallLocation\s+REG_SZ\s+(.+)/.exec(done.stdout.toString())?.[1]?.trim()
  return found && existsSync(found) ? found : null
}
