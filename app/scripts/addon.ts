// Builds the Rust add-on and the sandbox helper, and puts them where the app loads them from.
// `--release` (or `VIV_RELEASE=1`) builds optimized: the only build whose speed means anything (`bun scripts/perf.ts` uses it).
import { copyFileSync, mkdirSync } from 'node:fs'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dir, '..', '..')
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target')
const release = process.argv.includes('--release') || process.env.VIV_RELEASE === '1'
const profile = release ? 'release' : 'debug'
const built = Bun.spawnSync(['cargo', 'build', ...(release ? ['--release'] : []), '-p', 'vivianne-addon', '-p', 'vivianne-sandbox'], { cwd: root, stdout: 'inherit', stderr: 'inherit' })
if (built.exitCode !== 0) process.exit(built.exitCode ?? 1)
const library = { win32: 'vivianne_addon.dll', darwin: 'libvivianne_addon.dylib' }[process.platform as string] ?? 'libvivianne_addon.so'
mkdirSync(join(root, 'app', 'native'), { recursive: true })
copyFileSync(join(target, profile, library), join(root, 'app', 'native', 'vivianne.node'))
if (process.platform === 'win32') copyFileSync(join(target, profile, 'viv-sandbox-run.exe'), join(root, 'app', 'native', 'viv-sandbox-run.exe'))
