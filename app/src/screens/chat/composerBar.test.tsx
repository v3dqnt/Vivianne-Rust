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
