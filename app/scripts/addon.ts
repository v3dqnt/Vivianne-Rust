// Builds the Rust add-on and the sandbox helper, and puts them where the app loads them from.
// `--release` (or `VIV_RELEASE=1`) builds optimized: the only build whose speed means anything (`bun scripts/perf.ts` uses it).
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dir, '..', '..')
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target')
const release = process.argv.includes('--release') || process.env.VIV_RELEASE === '1'
const profile = release ? 'release' : 'debug'
const built = Bun.spawnSync(['cargo', 'build', ...(release ? ['--release'] : []), '-p', 'vivianne-addon', '-p', 'vivianne-sandbox'], { cwd: root, stdout: 'inherit', stderr: 'inherit' })
if (built.exitCode !== 0) process.exit(built.exitCode ?? 1)
const library = { win32: 'vivianne_addon.dll', darwin: 'libvivianne_addon.dylib' }[process.platform as string] ?? 'libvivianne_addon.so'
// `VIV_APP_ROOT` puts them somewhere else: a running Vivianne holds the ones in `app/native` open.
const out = join(process.env.VIV_APP_ROOT ?? join(root, 'app'), 'native')
mkdirSync(out, { recursive: true })
/** Puts `from` at `to`, unless it is already there. A file the running app holds open cannot be replaced: that is said in words. */
function put(from: string, to: string) {
  try {
    if (Buffer.compare(readFileSync(from), readFileSync(to)) === 0) return
  } catch {
    // no copy there yet
  }
  try {
    copyFileSync(from, to)
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'EBUSY' || (error as NodeJS.ErrnoException).code === 'EPERM') {
      console.error(`${to} is in use by a running Vivianne. Close it (or let its owner finish) and run this again.`)
      process.exit(1)
    }
    throw error
  }
}
put(join(target, profile, library), join(out, 'vivianne.node'))
if (process.platform === 'win32') put(join(target, profile, 'viv-sandbox-run.exe'), join(out, 'viv-sandbox-run.exe'))
