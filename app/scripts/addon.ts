// Builds the Rust add-on and puts it where the bridge loads it from.
import { copyFileSync, mkdirSync } from 'node:fs'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dir, '..', '..')
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target')
const built = Bun.spawnSync(['cargo', 'build', '-p', 'vivianne-addon'], { cwd: root, stdout: 'inherit', stderr: 'inherit' })
if (built.exitCode !== 0) process.exit(built.exitCode ?? 1)
const library = { win32: 'vivianne_addon.dll', darwin: 'libvivianne_addon.dylib' }[process.platform as string] ?? 'libvivianne_addon.so'
mkdirSync(join(root, 'app', 'native'), { recursive: true })
copyFileSync(join(target, 'debug', library), join(root, 'app', 'native', 'vivianne.node'))
