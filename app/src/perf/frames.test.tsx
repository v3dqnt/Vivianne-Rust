// Every page drawn offscreen, still and scrolling, held to the frame budget (RULES.md R2.1). Only meaningful with the
// optimized add-on, so it runs under `bun scripts/perf.ts`, which sets VIV_PERF=1; a plain test run skips it.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { Item } from '../bridge'
import type { ExplorePage } from '../bridge'
import { Explore, type ExploreCalls } from '../screens/explore/Explore'
import { App } from '../screens/shell/App'
import { createSession } from '../screens/shell/session'
import { PAGES, Settings } from '../screens/settings/Settings'
import { busy, standIn } from '../screens/usage/standIn'
import { Usage } from '../screens/usage/Usage'
import { frameCost, type Cost } from '../ui/frames'
import { mount } from '../ui/harness'

/** The display's refresh period at 120 Hz, in milliseconds (R2.1). `VIV_FRAME_BUDGET_MS` sets another. */
const BUDGET = Number(process.env.VIV_FRAME_BUDGET_MS ?? 8.3)
const run = process.env.VIV_PERF === '1' ? test : test.skip

const rows: Array<[string, Cost, Cost]> = []

async function measureScreen(name: string, node: Parameters<typeof mount>[0], settle = 300) {
  const screen = await mount(node, 1100, 800)
  await Bun.sleep(settle)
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

  // The window itself: the sidebar with the thread list, and a long thread with replies, code and tool rows.
  // A session apiece, and a wait for the shell's own start-up work (its preload runs 1.5 s after it opens), so one screen's timers are not in the next one's frames.
  await measureScreen('shell/sidebar+empty chat', <App session={createSession(folder)} />, 2000)
  const session = createSession(folder)
  const long = 'Here is how it works. The loop reads the request, picks a tool, runs it and reads what came back, then answers. '.repeat(6)
  const thread: Item[] = Array.from({ length: 40 }, (_, i): Item[] => [
    { kind: 'user', value: `Question ${i}: why does the parser drop the last line?` },
    { kind: 'tool', value: { id: `t${i}`, name: 'shell', args: {}, details: null, header: { symbol: 'terminal', verb: 'Ran', target: 'cargo test -p parser', chip: ['2 lines', 'ok'] }, body: null, output: 'ok\nok', is_error: false } },
    { kind: 'assistant', value: `${long}\n\n\`\`\`rust\nfn parse(input: &str) -> Vec<Line> {\n    input.lines().map(Line::from).collect()\n}\n\`\`\`\n\n- first point\n- second point` },
  ]).flat()
  const chat = await mount(<App session={session} />, 1100, 800)
  await chat.press('new-thread')
  const [row] = (await session.app.sidebar()).open
  session.thread(row!.id)!.apply([{ kind: 'reset', value: thread }])
  await Bun.sleep(2000)
  chat.renderer.flush()
  frameCost(chat, 30)
  rows.push(['chat/long thread', frameCost(chat), frameCost(chat, 120, true)])
  chat.unmount()

  // Explore with a full page of shared projects, and with a page of people found.
  const listings = Array.from({ length: 60 }, (_, i) => ({ id: `p${i}`, name: `Shared project ${i}`, summary: 'A tool the agent uses to prove what it says is done, shared by someone.', chips: [{ text: 'app', warning: false }, { text: 'ai', warning: false }] }))
  const page: ExplorePage = {
    connected: true, address: 'https://hub.example.com', defaultAddress: true, connecting: false,
    account: { user: null, shown: null, signInHost: 'accounts.example.com', waiting: null },
    front: { tab: 'discover', search: '', category: '', categories: ['tools'], looking: false, listings, more: false, yours: [], requests: [] },
    open: null, form: null, problem: null, notice: null,
  }
  const found = Array.from({ length: 40 }, (_, i) => ({ handle: `person${i}`, name: `Person ${i}`, bio: 'Builds agents.', avatarUrl: null, relation: 'none' as const }))
  const exploreCalls: ExploreCalls = {
    page: () => page,
    crowd: () => ({ signedIn: true, handle: 'me', projects: [], friends: { handle: 'me', friends: [], asked_me: [], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }),
    people: () => ({ query: 'p', found, open: null, problem: null }),
    question: () => null,
    run: async () => page,
  }
  await measureScreen('explore/projects', <Explore calls={exploreCalls} />)

  const line = (name: string, still: Cost, moving: Cost) =>
    `${name.padEnd(26)} still p99 ${still.p99Ms.toFixed(1).padStart(5)} max ${still.maxMs.toFixed(1).padStart(5)} | scrolling p99 ${moving.p99Ms.toFixed(1).padStart(5)} max ${moving.maxMs.toFixed(1).padStart(5)}`
  console.log(`\nFrame budget ${BUDGET} ms (p99)\n${rows.map(row => line(...row)).join('\n')}`)
  const over = rows.filter(([, still, moving]) => Math.max(still.p99Ms, moving.p99Ms) > BUDGET).map(([name]) => name)
  expect(over, 'screens over the frame budget').toEqual([])
}, 300_000)
