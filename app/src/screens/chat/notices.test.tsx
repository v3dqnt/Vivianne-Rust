// What the app says in a thread that is not the conversation: asking to be allowed, notes, warnings and errors.
import { expect, test } from 'bun:test'
import type { Item } from '../../bridge'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

async function open(items: Item[]) {
  const store = createThreadStore(standIn().chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  store.apply([{ kind: 'reset', value: items }])
  return screen
}

test('an approval says it needs one, over the command, and afterwards what was answered', async () => {
  const screen = await open([
    { kind: 'approval', value: { id: 'a', title: 'cargo publish', answer: null } },
    { kind: 'approval', value: { id: 'b', title: 'cargo test', answer: true } },
    { kind: 'approval', value: { id: 'c', title: 'rm -rf', answer: false } },
  ])
  await screen.shows('cargo publish')
  for (const words of ['Needs your approval', 'cargo test', 'Allowed.', 'Denied.']) expect(screen.said()).toContain(words)
  expect(await screen.there('allow-a')).toBe(true)
  expect(await screen.there('deny-a')).toBe(true)
  expect(await screen.there('allow-b')).toBe(false)
  screen.unmount()
}, 120_000)

test('an approval can be allowed with the thread switched to Auto, so the next ones are not asked', async () => {
  const stand = standIn()
  const store = createThreadStore(stand.chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  store.apply([{ kind: 'reset', value: [{ kind: 'approval', value: { id: 'a', title: 'ls -la', answer: null } }] }])
  await screen.press('allow-auto-a')
  expect(stand.asked.filter(call => call[0] === 'setMode' || call[0] === 'answer')).toEqual([['setMode', 'auto'], ['answer', 'a', true]])
  screen.unmount()
}, 120_000)

test('a short calm note is a marker in the thread; anything longer, or a problem, is boxed with its severity', async () => {
  const long = 'This coding agent cannot be steered while it works; send it again when it has finished.'
  const screen = await open([
    { kind: 'notice', value: 'Undid the last run.' },
    { kind: 'notice', value: long },
    { kind: 'notice', value: 'two\nlines' },
    { kind: 'alert', value: ['error', 'no disk'] },
    { kind: 'alert', value: ['warning', 'slow'] },
  ])
  await screen.shows('Warning: slow')
  for (const words of ['Undid the last run.', long, 'Error: no disk']) expect(screen.said()).toContain(words)
  expect(await screen.there('marker-0')).toBe(true)
  for (const index of [1, 2, 3, 4]) {
    expect(await screen.there(`notice-${index}`)).toBe(true)
    expect(await screen.there(`marker-${index}`)).toBe(false)
  }
  // Severity has a picture too, not colour alone; a plain note needs none.
  expect(await screen.there('notice-icon-3')).toBe(true)
  expect(await screen.there('notice-icon-4')).toBe(true)
  expect(await screen.there('notice-icon-1')).toBe(false)
  screen.unmount()
}, 120_000)
