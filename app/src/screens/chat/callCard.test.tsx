// A kept live call in the transcript: its length, its tasks and its words, and the buttons for its recording.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const call = (audio: string | null) => ({
  kind: 'call' as const,
  value: {
    id: '17-1',
    at: '2026-12-18 10:00',
    seconds: 65,
    after_users: 0,
    lines: [{ who: 'you' as const, text: 'switch to plan mode' }, { who: 'vivianne' as const, text: 'Done.' }],
    tasks: [{ name: 'set_mode', summary: 'plan', result: 'Changed. The mode is now plan.' }],
    audio,
  },
})

async function show(audio: string | null) {
  const { chat } = standIn()
  const store = createThreadStore(chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    900,
    900,
  )
  store.apply([{ kind: 'reset', value: [call(audio)] }])
  screen.renderer.flush()
  return screen
}

test('a call shows how long it was, what it changed and what was said, with its recording to play', async () => {
  const screen = await show('C:/Users/x/.viv/agent/media/calls/t/17-1.mp3')
  for (const words of ['Live call · 1:05', 'Mode: plan', 'Changed. The mode is now plan.', 'You: switch to plan mode', 'Vivianne: Done.', 'Play', 'Show']) await screen.shows(words)
  screen.unmount()
}, 120_000)

test('a call with no recording says so and offers nothing to play', async () => {
  const screen = await show(null)
  await screen.shows('No recording')
  expect(screen.said()).not.toContain('Play')
  screen.unmount()
}, 120_000)
