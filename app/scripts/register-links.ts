// Makes `vivianne://` links open this app on Windows: `bun scripts/register-links.ts`. It writes one key under the
// current user's classes (no administrator), pointing at bun and src/main.tsx; an installer would do this for a
// packaged app. `--remove` takes the key away again.
import { resolve } from 'node:path'

if (process.platform !== 'win32') {
  console.log('Only Windows is handled here; a packaged app registers its scheme itself on macOS.')
  process.exit(0)
}
const key = 'HKCU\Software\Classes\vivianne'
const run = (args: string[]) => {
  const done = Bun.spawnSync(['reg', ...args], { stdout: 'ignore', stderr: 'pipe' })
  if (done.exitCode !== 0) throw new Error(`reg ${args[0]} failed: ${done.stderr.toString().trim()}`)
}
if (process.argv.includes('--remove')) {
  run(['delete', key, '/f'])
  console.log('vivianne:// links no longer open this app.')
} else {
  const command = `"${process.execPath}" "${resolve(import.meta.dir, '..', 'src', 'main.tsx')}" "%1"`
  run(['add', key, '/ve', '/d', 'URL:Vivianne', '/f'])
  run(['add', key, '/v', 'URL Protocol', '/d', '', '/f'])
  run(['add', `${key}\shell\open\command`, '/ve', '/d', command, '/f'])
  console.log('vivianne:// links now open this app.')
}
