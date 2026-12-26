// Builds the add-on, then runs the tests with the offline provider and a home of their own (never the real ~/.viv).
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const app = resolve(import.meta.dir, '..')
const addon = Bun.spawnSync(['bun', join(app, 'scripts', 'addon.ts')], { stdout: 'inherit', stderr: 'inherit' })
if (addon.exitCode !== 0) process.exit(addon.exitCode ?? 1)
const home = mkdtempSync(join(tmpdir(), 'viv-app-home-'))
const run = Bun.spawnSync(['bun', 'test', './src'], {
  cwd: app,
  // Never the machine's sign-ins or keys, and no service but one on 127.0.0.1 (`keychain_store::offline`).
  env: { ...process.env, VIV_HOME: home, VIV_DEMO: '1', VIV_OFFLINE_SIGNINS: '1' },
  stdout: 'inherit',
  stderr: 'inherit',
})
rmSync(home, { recursive: true, force: true })
process.exit(run.exitCode ?? 1)
