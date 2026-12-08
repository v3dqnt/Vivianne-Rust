// Every page drawn offscreen, still and scrolling, held to the frame budget (RULES.md R2.1). Only meaningful with the
// optimized add-on, so it runs under `bun scripts/perf.ts`, which sets VIV_PERF=1; a plain test run skips it.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { PAGES, Settings } from '../screens/settings/Settings'
import { busy, standIn } from '../screens/usage/standIn'
import { Usage } from '../screens/usage/Usage'
import { frameCost, type Cost } from '../ui/frames'
import { mount } from '../ui/harness'

/** The display's refresh period at 120 Hz, in milliseconds (R2.1). `VIV_FRAME_BUDGET_MS` sets another. */
const BUDGET = Number(process.env.VIV_FRAME_BUDGET_MS ?? 8.3)
const run = process.env.VIV_PERF === '1' ? test : test.skip

const rows: Array<[string, Cost, Cost]> = []

async function measureScreen(name: string, node: Parameters<typeof mount>[0]) {
  const screen = await mount(node, 1100, 800)
  await Bun.sleep(300)
  screen.renderer.flush()
  frameCost(screen, 30)
  rows.push([name, frameCost(screen), frameCost(screen, 120, true)])
  screen.unmount()
}

run('every page draws within the frame budget, still and scrolling', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-perf-'))
  for (const entry of PAGES) await measureScreen(`settings/${entry.id}`, <Settings folder={folder} at={entry.id} />)
  // A full page: an empty one draws next to nothing, which is how a slow Usage page went unseen.
  const { calls } = standIn(busy)
  await measureScreen('usage', <Usage calls={calls} />)

  const line = (name: string, still: Cost, moving: Cost) =>
    `${name.padEnd(26)} still p99 ${still.p99Ms.toFixed(1).padStart(5)} max ${still.maxMs.toFixed(1).padStart(5)} | scrolling p99 ${moving.p99Ms.toFixed(1).padStart(5)} max ${moving.maxMs.toFixed(1).padStart(5)}`
  console.log(`\nFrame budget ${BUDGET} ms (p99)\n${rows.map(row => line(...row)).join('\n')}`)
  const over = rows.filter(([, still, moving]) => Math.max(still.p99Ms, moving.p99Ms) > BUDGET).map(([name]) => name)
  expect(over, 'screens over the frame budget').toEqual([])
}, 300_000)
