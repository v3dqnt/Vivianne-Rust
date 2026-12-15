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
  for (const testId of ['attach', 'access', 'model', 'voice', 'send']) expect([testId, await tall(testId)]).toEqual([testId, 28])
  store.apply([{ kind: 'controls', value: { mode: 'plan', sandbox: 'workspace-write', team: null } }, { kind: 'running', value: true }])
  for (const testId of ['plan-chip', 'stop']) expect([testId, await tall(testId)]).toEqual([testId, 28])
  screen.unmount()
}, 120_000)

test('at a narrow chat width the buttons under the box shrink and clip instead of lying over each other', async () => {
  const { chat } = standIn()
  const store = createThreadStore(chat, async () => {})
  for (const width of [340, 460, 900]) {
    const screen = await mount(
      <div style={{ display: 'flex', flexDirection: 'column', width, flexShrink: 0 }}>
        <Chat store={store} place={{ name: 'a-rather-long-project-folder-name', path: '/p', folders: [], pick: () => {}, add: () => {}, git: () => {} }} />
      </div>,
      1100,
      900,
    )
    const box = async (testId: string) => {
      await screen.until(() => screen.there(testId))
      return screen.window.getByTestId(testId).bounds()
    }
    const left = await box('composer-left')
    const [model, send] = [await box('model'), await box('send')]
    // The left side ends before the model begins, and nothing runs past the box's right edge.
    expect(left.x + left.width).toBeLessThanOrEqual(model.x + 1)
    expect(model.x + model.width).toBeLessThanOrEqual(send.x + 1)
    expect(send.x + send.width).toBeLessThanOrEqual(width + 60)
    screen.unmount()
  }
}, 120_000)
