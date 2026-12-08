// What stands under and around a message: copying, quoting, going back, a masked credential, and other voices.
import { expect, test } from 'bun:test'
import type { Item } from '../../bridge'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

async function thread(items: Item[]) {
  const { chat, asked } = standIn()
  const copied: string[] = []
  const store = createThreadStore(chat, async text => void copied.push(text))
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    900,
    1000,
  )
  store.apply([{ kind: 'reset', value: items }])
  screen.renderer.flush()
  return { screen, store, asked, copied }
}

test('a reply can be quoted, the quote shows over the box and goes with the next message', async () => {
  const { screen, asked, copied } = await thread([
    { kind: 'user', value: '> the first passage\n\nwhy that?' },
    { kind: 'assistant', value: 'Because of the parser.' },
  ])
  await screen.shows('why that?')
  expect(await screen.window.getByTestId('quoted-0-0').textContent()).toBe('the first passage')
  // Only the person's own message can be gone back to, and only a reply quoted.
  expect([await screen.there('rewind-0'), await screen.there('rewind-1'), await screen.there('quote-0'), await screen.there('quote-1')]).toEqual([true, false, false, true])

  await screen.press('copy-1')
  await screen.until(() => copied.length === 1)
  expect(copied).toEqual(['Because of the parser.'])

  await screen.press('quote-1')
  await screen.until(() => screen.there('quote-card-0'))
  await screen.press('quote-1')
  expect(await screen.there('quote-card-1')).toBe(false)
  await screen.press('unquote-0')
  expect(await screen.there('quote-card-0')).toBe(false)

  await screen.press('quote-1')
  // The caret is left in the box.
  screen.renderer.simulateKeystrokes('s o')
  screen.renderer.simulateKeystrokes('enter')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['send', { text: 'so', quotes: ['Because of the parser.'], attachments: [], thinking: 'medium' }])
  expect(await screen.there('quote-card-0')).toBe(false)
  screen.unmount()
}, 120_000)

test('going back before a message is asked about first, and what Rust leaves for the clipboard goes there', async () => {
  const { screen, store, asked, copied } = await thread([{ kind: 'user', value: 'delete it all' }])
  await screen.press('rewind-0')
  await screen.shows('Go back to before this message')
  await screen.shows('Cut the conversation back to this message')
  await screen.press('confirm-no')
  expect(asked).toEqual([])
  await screen.press('rewind-0')
  await screen.shows('src/new.rs')
  await screen.press('confirm-yes')
  await screen.press('undo-sure')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['undoApply', 'rewind', 0, ['src/main.rs', 'src/new.rs'], true])
  store.apply([{ kind: 'copy', value: 'delete it all' }])
  await screen.until(() => copied.length === 1)
  expect(copied).toEqual(['delete it all'])
  screen.unmount()
}, 120_000)

const KEY = 'sk-abcdefghij1234567890abcd'

test('a credential is drawn masked until asked for, and is never copied', async () => {
  const { screen, copied } = await thread([{ kind: 'user', value: `use ${KEY} here` }])
  await screen.shows('Show secret')
  expect(screen.said()).not.toContain(KEY)
  await screen.press('reveal-0')
  await screen.shows(KEY)
  await screen.shows('Hide secret')
  await screen.press('copy-0')
  await screen.until(() => copied.length === 1)
  expect(copied[0]).not.toContain(KEY)
  await screen.press('reveal-0')
  await screen.until(() => !screen.said().includes(KEY))
  screen.unmount()
}, 120_000)

test("another model's review and the app's own note are framed under their own headings", async () => {
  const { screen } = await thread([
    { kind: 'user', value: 'Another model (opus) reviewed pull request #12:\nIt leaks a handle.' },
    { kind: 'user', value: '[The files were changed outside the app]' },
  ])
  await screen.shows('Review of pull request #12 by opus')
  await screen.shows('It leaks a handle.')
  await screen.shows('Note to the agent')
  await screen.shows('The files were changed outside the app')
  expect(screen.said()).not.toContain('Another model (')
  screen.unmount()
}, 120_000)

test('going back lets files be left out, shows what would be cut and a file\'s change, and can leave the conversation alone', async () => {
  const { screen, asked } = await thread([{ kind: 'user', value: 'delete it all' }, { kind: 'assistant', value: 'Done, it is gone.' }])
  await screen.press('rewind-0')
  for (const words of ['Go back to before this message', '2 messages go', 'delete it all', 'Done, it is gone.', 'Files · 2 of 3 chosen', 'src/main.rs', 'Cannot be put back', 'The file changed after this moment']) await screen.shows(words)
  await screen.press('undo-open-src/main.rs')
  await screen.shows('+new')
  await screen.press('undo-file-src/new.rs')
  await screen.shows('Files · 1 of 3 chosen')
  await screen.press('undo-cut')
  await screen.shows('The conversation stays as it is.')
  await screen.press('confirm-yes')
  await screen.shows('This will put back 1 file.')
  await screen.press('undo-back')
  await screen.press('confirm-yes')
  await screen.press('undo-sure')
  await screen.until(() => asked.length === 1)
  expect(asked[0]).toEqual(['undoApply', 'rewind', 0, ['src/main.rs'], false])
  screen.unmount()
}, 120_000)
