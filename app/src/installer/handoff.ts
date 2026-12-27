// What the installer starts just before it ends. Bun on Windows ends a child along with its parent unless it is
// detached, and a detached PowerShell never runs, so a command that must outlive the installer goes through `cmd /c start`.
import { join } from 'node:path'

/** What the installer sets for itself to draw its own window. The app must not inherit it: the folder is deleted. */
const OWN = ['VIV_APP_ROOT', 'NAPI_RS_NATIVE_LIBRARY_PATH']

/** How the installed app is started: on its own, with the environment the installer was given. */
export function appStart(dir: string, env: Record<string, string | undefined> = process.env) {
  const clean = Object.fromEntries(Object.entries(env).filter(([name]) => !OWN.includes(name.toUpperCase())))
  return { command: [join(dir, 'vivianne.exe')], options: { stdio: ['ignore', 'ignore', 'ignore'] as ['ignore', 'ignore', 'ignore'], detached: true, env: clean } }
}

/** Removal with no window, as `--uninstall --quiet` runs it: never settings or threads. */
export function removeQuietly(uninstall: (dir: string, settings: boolean, report: () => void) => Promise<void>, dir: string) {
  return uninstall(dir, false, () => {})
}

/** Deletes a folder once this program, which may be running from it, has ended. */
export function removeLater(dir: string, pid = process.pid) {
  const quoted = dir.replaceAll("'", "''")
  return {
    command: ['cmd.exe', '/d', '/c', 'start', '', '/b', 'powershell.exe', '-NoProfile', '-Command', `Wait-Process -Id ${pid} -ErrorAction SilentlyContinue; Start-Sleep 1; Remove-Item -LiteralPath '${quoted}' -Recurse -Force`],
    options: { stdio: ['ignore', 'ignore', 'ignore'] as ['ignore', 'ignore', 'ignore'], detached: true, windowsHide: true },
  }
}
