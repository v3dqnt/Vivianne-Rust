// A tool call in the transcript: a row saying what ran and how it went, and under it a view made for that tool.
import { expect, test } from 'bun:test'
import type { Item, ToolBody, ToolHeader } from '../../bridge'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const call = (id: string, header: ToolHeader, body: ToolBody | null, output: string | null = 'raw words', failed = false): Item => ({
  kind: 'tool',
  value: { id, name: header.verb, args: {}, output, is_error: failed, details: null, header, body },
})

const head = (verb: string, chip: ToolHeader['chip'] = null): ToolHeader => ({ symbol: 'file_text', verb, target: `${verb}.rs`, chip })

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

test('a running call says so, a finished one opens on a press, and a failed one starts open', async () => {
  const screen = await open([
    call('run', head('Ran'), null, null),
    call('read', head('Read', ['2 lines', 'plain']), { kind: 'read', value: { rows: [[41, 'fn main() {}']], notes: ['[2 lines total]'] } }),
    call('bad', head('Wrote', ['Failed', 'bad']), { kind: 'failed' }, 'no such folder', true),
  ])
  await screen.shows('no such folder')
  for (const words of ['Ran', 'Ran.rs', 'Running…', 'Read', '2 lines', 'Failed']) expect(screen.said()).toContain(words)
  expect(await screen.there('tool-running-run')).toBe(true)
  expect(await screen.there('tool-running-read')).toBe(false)
  expect(await screen.there('tool-body-read')).toBe(false)
  expect(await screen.there('tool-body-run')).toBe(false)

  await screen.press('tool-read')
  await screen.shows('fn main() {}')
  for (const words of ['41', '[2 lines total]']) expect(screen.said()).toContain(words)
  await screen.press('tool-read')
  await screen.until(async () => !(await screen.there('tool-body-read')))
  await screen.press('tool-bad')
  await screen.until(async () => !(await screen.there('tool-body-bad')))
  screen.unmount()
}, 120_000)

test('each tool has a view of its own', async () => {
  const views: [string, ToolBody, string[]][] = [
    ['ls', { kind: 'ls', value: { rows: [{ depth: 0, name: 'src', is_dir: true }, { depth: 1, name: 'lib.rs', is_dir: false }], notes: ['and more'] } }, ['src', 'lib.rs', 'and more']],
    ['grep', { kind: 'grep', value: { files: [['a.rs', [[3, 'let x'], [9, 'x()']]]], notes: ['4 more matches'] } }, ['a.rs', '2', '3', 'let x', 'x()', '4 more matches']],
    ['glob', { kind: 'glob', value: { paths: [], note: null } }, ['No files found']],
    ['paths', { kind: 'glob', value: { paths: ['b/c.toml'], note: 'Results truncated' } }, ['b/c.toml', 'Results truncated']],
    ['search', { kind: 'search', value: { header: 'h', hits: [{ location: 'a.rs:1-2', score: '0.5', preview: ['let y'] }], notes: [] } }, ['a.rs:1-2', 'score 0.5', 'let y']],
    ['facts', { kind: 'facts', value: { facts: [['Package manager', 'cargo']], structure: ['README.md'] } }, ['Package manager', 'cargo', 'README.md']],
    ['clean', { kind: 'clean', value: 'No errors here' }, ['No errors here']],
    ['unchecked', { kind: 'unchecked', value: "Couldn't check it" }, ["Couldn't check it"]],
    ['problems', { kind: 'problems', value: [{ text: 'ERROR bad thing', error: true }] }, ['ERROR bad thing']],
    ['diff', { kind: 'diff', value: { removed: ['old line'], added: ['new line'] } }, ['- old line', '+ new line']],
    ['plain', { kind: 'plain' }, ['raw words']],
  ]
  for (const [id, body, words] of views) {
    const screen = await open([call(id, head(id), body)])
    await screen.press(`tool-${id}`)
    await screen.until(() => screen.there(`tool-body-${id}`))
    await screen.shows(words.at(-1)!)
    for (const word of words) expect(screen.said()).toContain(word)
    // The view takes the place of the raw words.
    if (id !== 'plain') expect(screen.said()).not.toContain('raw words')
    screen.unmount()
  }
}, 120_000)

test('a memory the agent wrote shows what it said and can be taken back from its row', async () => {
  const forgotten: string[] = []
  const store = createThreadStore({ ...standIn().chat, forgetMemory: async id => (forgotten.push(id), 'ok') }, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    1100,
    900,
  )
  const header: ToolHeader = { symbol: 'search', verb: 'Remembered', target: 'for later', chip: null }
  store.apply([{ kind: 'reset', value: [call('m1', header, { kind: 'remembered', value: { id: 'abcdef1234', text: 'use sqlite' } })] }])
  await screen.press('tool-m1')
  await screen.shows('use sqlite')
  await screen.press('forget-abcdef1234')
  await screen.shows('Forgotten.')
  expect(forgotten).toEqual(['abcdef1234'])
  screen.unmount()
}, 120_000)

test('the council and the advisor read as a verdict, the question, and points under who made them', async () => {
  const body: ToolBody = {
    kind: 'review',
    value: { council: true, verdict: 'revise', question: 'Is the ranking sound?', facts: 3, points: [['claude-acp', 'Verify each item first.'], ['codex-acp', 'The schema has no index.'], ['claude-acp', 'Count #11 once.']], needs: [] },
  }
  const screen = await open([call('rev', head('Council reviewed', ['Changes suggested', 'bad']), body, 'raw words', false)])
  await screen.press('tool-rev')
  for (const words of ['Changes suggested', '3 facts considered', 'Is the ranking sound?', 'claude-acp', 'codex-acp', '• Verify each item first.', '• The schema has no index.']) await screen.shows(words)
  expect(screen.said()).not.toContain('Council verdict')
  screen.unmount()
}, 60_000)

test('a row says how it went: a ring while it runs, a quiet tick when it worked, Failed in words when it did not', async () => {
  const screen = await open([
    call('run', head('Ran'), null, null),
    call('read', head('Read', ['2 lines', 'plain']), { kind: 'read', value: { rows: [[1, 'x']], notes: [] } }),
    call('bad', head('Wrote', ['Failed', 'bad']), { kind: 'failed' }, 'no such folder', true),
  ])
  await screen.shows('no such folder')
  expect(await screen.there('tool-status-run')).toBe(false)
  expect(await screen.there('tool-running-run')).toBe(true)
  expect(await screen.there('tool-badge-read')).toBe(true)
  expect(screen.said()).not.toContain('Completed')
  expect(await screen.there('tool-status-read')).toBe(true)
  expect(await screen.there('tool-status-bad')).toBe(true)
  expect(screen.said()).toContain('Failed')
  screen.unmount()
}, 120_000)

test('a command that exits with a failure is Failed even though the call itself did not error, and a long command stays clear of the chip and pill', async () => {
  const long = 'cd C:/Users/someone/Work/a-very-long-project-name/packages && find . -type f -name "*.ts" | xargs grep -n TODO | head -50'
  const screen = await open([
    { kind: 'tool', value: { id: 'sh', name: 'shell', args: {}, output: 'exit 1', is_error: false, details: null, header: { symbol: 'terminal', verb: 'Ran', target: long, chip: ['exit 1', 'bad'] }, body: null } },
  ])
  await screen.shows('exit 1')
  expect(await screen.there('tool-status-sh')).toBe(true)
  expect(screen.said()).toContain('Failed')
  expect(screen.said()).not.toContain('Completed')
  screen.unmount()
}, 120_000)
