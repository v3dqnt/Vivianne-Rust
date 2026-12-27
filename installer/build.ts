// Builds Vivianne's own installer: stages the files, packs them into one payload, and compiles the installer
// (`app/src/installer`) with the payload inside it. `bun installer/build.ts [--skip-rust]`: --skip-rust reuses target/release.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { pack } from '../app/src/installer/payload'

const root = resolve(import.meta.dir, '..')
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target')
const stage = join(import.meta.dir, 'stage')
const out = join(import.meta.dir, 'out')
const version = /^version\s*=\s*"([^"]+)"/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8').split('[workspace.package]')[1] ?? '')?.[1]
if (!version) throw new Error('No workspace version in Cargo.toml.')

/** Runs a program, and stops the build with its exit code if it fails. */
function run(program: string, args: string[], cwd = root) {
  const done = Bun.spawnSync([program, ...args], { cwd, stdout: 'inherit', stderr: 'inherit' })
  if (done.exitCode !== 0) {
    console.error(`${program} ${args.join(' ')} failed (${done.exitCode}).`)
    process.exit(done.exitCode ?? 1)
  }
}
/** Every file under `dir`, as a path relative to it. */
function files(dir: string): string[] {
  return readdirSync(dir).flatMap(name => {
    const path = join(dir, name)
    return statSync(path).isDirectory() ? files(path) : [relative(stage, path)]
  })
}

if (!process.argv.includes('--skip-rust')) run('cargo', ['build', '--release', '-p', 'vivianne-addon', '-p', 'vivianne-sandbox', '-p', 'vivianne-cli'])

/** Marks a program as a window app, so Windows opens no terminal with it. Bun 1.3.5's --windows-hide-console does not. */
function windowed(exe: string) {
  const bytes = readFileSync(exe)
  const subsystem = bytes.readUInt32LE(0x3c) + 24 + 68
  bytes.writeUInt16LE(2, subsystem)
  writeFileSync(exe, bytes)
}

rmSync(stage, { recursive: true, force: true })
mkdirSync(join(stage, 'native'), { recursive: true })
mkdirSync(out, { recursive: true })
run('bun', ['build', '--compile', '--target=bun-windows-x64', '--windows-hide-console', '--windows-title=Vivianne', '--outfile', join(stage, 'vivianne.exe'), 'src/launch.ts'], join(root, 'app'))
windowed(join(stage, 'vivianne.exe'))
copyFileSync(join(target, 'release', 'vivianne_addon.dll'), join(stage, 'native', 'vivianne.node'))
copyFileSync(join(target, 'release', 'viv-sandbox-run.exe'), join(stage, 'native', 'viv-sandbox-run.exe'))
copyFileSync(join(root, 'app', 'node_modules', '@gpuix', 'native-win32-x64-msvc', 'gpuix-native.win32-x64-msvc.node'), join(stage, 'native', 'gpuix-native.win32-x64-msvc.node'))
copyFileSync(join(target, 'release', 'viv.exe'), join(stage, 'viv.exe'))
console.log(`Staged Vivianne ${version} in ${stage}`)

const payload = pack(files(stage).map(path => ({ path, bytes: readFileSync(join(stage, path)) })))
writeFileSync(join(stage, 'payload.bin'), payload)
console.log(`Packed ${(payload.length / 1024 / 1024).toFixed(0)} MB`)

const exe = join(out, `Vivianne-${version}-setup.exe`)
run('bun', ['build', '--compile', '--target=bun-windows-x64', '--windows-hide-console', '--windows-title=Vivianne Setup', `--define=SETUP_VERSION=${JSON.stringify(version)}`, '--outfile', exe, 'src/installer/launch.ts'], join(root, 'app'))
windowed(exe)
console.log(`Built ${exe}`)
