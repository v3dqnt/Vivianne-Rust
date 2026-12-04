// The message box and its row of buttons.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

async function open() {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  const sent = () => asked.filter(call => call[0] === 'send')
  return { screen, store, asked, sent }
}

test('the empty box says who it writes to, and in plan mode what to describe', async () => {
  const { screen, store } = await open()
  await screen.shows('Message Vivianne…')
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: 'workspace-write', team: null } }])
  await screen.shows('Describe your task to generate a plan')
  screen.unmount()
}, 120_000)

test('Send waits for words or a file, a file alone can be sent, and while a run works the button stops it', async () => {
  const { screen, store, asked, sent } = await open()
  await screen.press('send')
  expect(sent()).toEqual([])

  store.addAttachments(['C:/work/notes.txt'])
  await screen.shows('notes.txt')
  await screen.press('send')
  expect(sent()).toEqual([['send', { text: '', quotes: [], attachments: ['C:/work/notes.txt'], thinking: 'medium' }]])

  store.apply([{ kind: 'running', value: true }])
  await screen.until(async () => !(await screen.there('send')))
  await screen.press('stop')
  expect(asked.at(-1)).toEqual(['cancel'])
  // Voice is not there yet, but its place is.
  expect(await screen.there('voice')).toBe(true)
  screen.unmount()
}, 120_000)

test('files dropped on the box go along with the next message', async () => {
  const { screen, store } = await open()
  await screen.until(() => screen.there('composer-card'))
  const card = await screen.window.getByTestId('composer-card').bounds()
  // The wrapper has no call of its own for a drop: it goes to the native renderer, and what it raises is handed on.
  const { native } = screen.renderer as unknown as { native: { simulateFileDrop(x: number, y: number, paths: string[]): void } }
  native.simulateFileDrop(card.x + card.width / 2, card.y + 10, ['C:/work/a.rs', 'C:/work/b.rs'])
  screen.renderer.dispatchNativeEvents()
  await screen.until(() => store.snapshot().attachments.length === 2)
  await screen.shows('a.rs')
  screen.unmount()
}, 120_000)

test('one selector names what the agent may do, and its menu sets the mode and the file access', async () => {
  const { screen, store, asked } = await open()
  // A held-back file access is named on the button, so a limit is never out of sight.
  await screen.shows('Ask for approval · Workspace Write')
  await screen.press('access')
  for (const words of ['Ask for approval: You approve each change.', 'Auto: Acts without asking.', 'Plan: Changes nothing.', 'File access', 'Read Only', "Workspace Write (this machine can't: commands are refused)", 'Full access']) await screen.shows(words)
  await screen.press('menu-mode-auto')
  expect(asked.at(-1)).toEqual(['setMode', 'auto'])

  await screen.press('access')
  await screen.press('menu-access-read-only')
  expect(asked.at(-1)).toEqual(['setSandbox', 'read-only'])

  // Full access takes the limits away, so it is asked about first.
  await screen.press('access')
  await screen.press('menu-access-danger-full-access')
  await screen.shows('Enable Full access?')
  expect(screen.said()).toContain('Commands and edits can then write anywhere you can, outside the project too. Only use it when you trust the current task.')
  expect(asked.at(-1)).toEqual(['setSandbox', 'read-only'])
  await screen.press('access-yes')
  expect(asked.at(-1)).toEqual(['setSandbox', 'danger-full-access'])

  store.apply([{ kind: 'controls', value: { mode: 'auto', sandbox: 'danger-full-access', team: null } }])
  await screen.until(async () => (await screen.window.getByTestId('access').textContent()) === 'Auto')
  screen.unmount()
}, 120_000)

test('while planning a chip says so and leaves plan mode; a coding agent has no file access to choose', async () => {
  const { screen, store, asked } = await open()
  await screen.until(() => screen.there('access'))
  expect(await screen.there('plan-chip')).toBe(false)
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: null, team: null } }])
  await screen.press('plan-chip')
  expect(asked.at(-1)).toEqual(['leavePlan'])
  await screen.press('access')
  await screen.shows('Auto: Acts without asking.')
  expect(screen.said()).not.toContain('File access')
  screen.unmount()
}, 120_000)

test('the caret stays in the box when the first words move it to the bottom', async () => {
  const { screen, store } = await open()
  await screen.type('composer', 'h i')
  await screen.until(() => store.snapshot().draft === 'hi')
  store.apply([{ kind: 'reset', value: [{ kind: 'user', value: 'earlier' }] }])
  await screen.shows('earlier')
  screen.renderer.simulateKeystrokes('x')
  await screen.until(() => store.snapshot().draft === 'hix')
  screen.unmount()
}, 120_000)
