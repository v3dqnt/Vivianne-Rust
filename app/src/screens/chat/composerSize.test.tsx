// Everything under the message box is big enough to be hit, and the row's buttons stand the same height.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

test('the buttons under the box are one comfortable height', async () => {
  const { chat } = standIn()
  const store = createThreadStore(chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  const tall = async (testId: string) => {
    await screen.until(() => screen.there(testId))
    return Math.round((await screen.window.getByTestId(testId).bounds()).height)
  }
  for (const testId of ['attach', 'access', 'thinking', 'model', 'voice', 'send']) expect([testId, await tall(testId)]).toEqual([testId, 28])
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: 'workspace-write', team: null } }, { kind: 'running', value: true }])
  for (const testId of ['plan-chip', 'stop']) expect([testId, await tall(testId)]).toEqual([testId, 28])
  screen.unmount()
}, 120_000)
