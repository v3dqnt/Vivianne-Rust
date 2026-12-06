// Builds the optimized add-on, then draws every screen offscreen and holds its frames to the budget (never the real ~/.viv).
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const app = resolve(import.meta.dir, '..')
const addon = Bun.spawnSync(['bun', join(app, 'scripts', 'addon.ts'), '--release'], { stdout: 'inherit', stderr: 'inherit' })
if (addon.exitCode !== 0) process.exit(addon.exitCode ?? 1)
const home = mkdtempSync(join(tmpdir(), 'viv-perf-home-'))
const run = Bun.spawnSync(['bun', 'test', './src/perf'], {
  cwd: app,
  env: { ...process.env, VIV_HOME: home, VIV_DEMO: '1', VIV_PERF: '1' },
  stdout: 'inherit',
  stderr: 'inherit',
})
rmSync(home, { recursive: true, force: true })
process.exit(run.exitCode ?? 1)
