// What the conversation looks like to read: why a call was made, a script shown with what it printed, source coloured
// by its language, and a reply's markdown in all its parts. (How the type gives way in a narrow window is in
// `ui/typeset.test.ts`: the test window does not take a size.)
import { expect, test } from 'bun:test'
import type { Item, ToolBody, ToolHeader } from '../../bridge'
import { mount } from '../../ui/harness'
import { tree } from '../../ui/looked'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const header = (verb: string, target: string, chip: ToolHeader['chip'] = null): ToolHeader => ({ symbol: 'terminal', verb, target, chip })

const call = (id: string, name: string, args: unknown, head: ToolHeader, body: ToolBody | null, output: string | null = ''): Item => ({
  kind: 'tool',
  value: { id, name, args, output, is_error: body?.kind === 'failed', details: null, header: head, body },
})

async function open(items: Item[]) {
  const store = createThreadStore(standIn().chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    1100,
    1600,
  )
  store.apply([{ kind: 'reset', value: items }])
  return screen
}

test('a call says why it was made under its row, and a call that does not say leaves the row as it was', async () => {
  const screen = await open([
    call('a', 'read', { path: 'a.rs', why: 'to see how the loop ends' }, header('Read', 'a.rs'), { kind: 'plain' }, 'x'),
    call('b', 'read', { path: 'b.rs' }, header('Read', 'b.rs'), { kind: 'plain' }, 'y'),
  ])
  await screen.shows('to see how the loop ends')
  expect(await screen.there('tool-why-a')).toBe(true)
  expect(await screen.there('tool-why-b')).toBe(false)
  screen.unmount()
}, 120_000)

test('a script opens as its command and what it printed, and a failed one says error', async () => {
  const screen = await open([
    call('ok', 'shell', { command: 'cargo test --workspace' }, header('Ran', 'cargo test --workspace', ['exit 0', 'good']), { kind: 'plain' }, 'test result: ok. 12 passed'),
    call('quiet', 'shell', { command: 'git fetch' }, header('Ran', 'git fetch', ['exit 0', 'good']), { kind: 'plain' }, ''),
    call('bad', 'shell', { command: 'cargo build' }, header('Ran', 'cargo build', ['exit 101', 'bad']), { kind: 'failed' }, 'error[E0432]: unresolved import'),
  ])
  await screen.shows('error[E0432]: unresolved import')
  // The failed one starts open: its command, a label that says Error, and the words.
  expect(screen.said()).toContain('Shell')
  expect(screen.said()).toContain('Error')
  await screen.press('tool-ok')
  await screen.shows('test result: ok. 12 passed')
  expect(screen.said()).toContain('Output')
  await screen.press('tool-quiet')
  await screen.shows('No output')
  const sources = tree(screen.renderer).filter(({ node }) => node.type === 'code')
  expect(sources.length).toBeGreaterThanOrEqual(3)
  screen.unmount()
}, 120_000)

test('a file read from its first line is source, named for its language', async () => {
  const screen = await open([
    call('src', 'read', { path: 'crates/core/src/lib.rs' }, header('Read', 'crates/core/src/lib.rs', ['2 lines', 'plain']), { kind: 'read', value: { rows: [[1, 'pub fn run() {}'], [2, 'fn main() {}']], notes: [] } }, 'x'),
  ])
  await screen.press('tool-src')
  await screen.shows('Rust')
  expect(screen.said()).toContain('crates/core/src/lib.rs')
  screen.unmount()
}, 120_000)

const REPLY = [
  '# A heading',
  '',
  'Some words with `inline code`, **bold** and a [link](https://example.com).',
  '',
  '## Steps',
  '',
  '1. First',
  '2. Second',
  '',
  '- one',
  '- two',
  '',
  '> a quoted line',
  '',
  '| Name | Value |',
  '| --- | --- |',
  '| alpha | 1 |',
  '',
  '```ts',
  'const answer: number = 42',
  '```',
  '',
  '```',
  'no language here',
  '```',
].join('\n')

test('a reply draws every part of its markdown', async () => {
  const screen = await open([{ kind: 'assistant', value: REPLY }])
  await screen.shows('const answer: number = 42')
  for (const words of ['A heading', 'Steps', 'First', 'two', 'a quoted line', 'alpha', 'TypeScript', 'no language here']) expect(screen.said()).toContain(words)
  // The column holds to the reading width the person chose: a line of the reply is never wider than it.
  expect((await screen.window.getByTestId('entry-0').bounds()).width).toBeLessThanOrEqual(720)
  screen.unmount()
}, 120_000)

test('a long listing shows its first rows and offers the rest, and a path reads as folder and file', async () => {
  const rows = Array.from({ length: 30 }, (_, at) => ({ depth: 0, name: `entry-${at}.md`, is_dir: false }))
  const screen = await open([
    call('ls', 'ls', { path: 'docs' }, { symbol: 'folder_open', verb: 'Listed', target: 'C:\work\repo\docs', chip: null }, { kind: 'ls', value: { rows, notes: ['30 entries'] } }, 'x'),
  ])
  await screen.press('tool-ls')
  await screen.shows('entry-0.md')
  expect(screen.said()).toContain('Show all 30 entries')
  expect(screen.said()).not.toContain('entry-29.md')
  expect(screen.said()).toContain('30 entries')
  await screen.press('tool-ls')
  screen.unmount()
}, 120_000)

test('/ui-debug fills the thread with one of everything, and sends nothing', async () => {
  const stand = standIn()
  const store = createThreadStore(stand.chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    1100,
    1600,
  )
  store.setDraft('/ui-debug')
  store.send()
  await screen.shows('UI debug thread')
  expect(stand.asked.filter(call => call[0] === 'send')).toEqual([])
  expect(store.snapshot().items.length).toBeGreaterThan(30)
  screen.unmount()
}, 120_000)
