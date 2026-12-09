// The line that says what a run is doing, over a stand-in conversation fed by hand.
import { expect, test } from 'bun:test'
import type { Item, ToolItem } from '../../bridge'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const tool: ToolItem = { id: 't', name: 'repo_overview', args: {}, output: null, is_error: false, details: null, header: { symbol: 'search', verb: 'Overview', target: 'here', chip: null }, body: null }

test('while a run works, the line over the box says what it is doing and for how long', async () => {
  const store = createThreadStore(standIn().chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  const says = async (items: Item[], words: string) => {
    store.apply([{ kind: 'reset', value: items }])
    await screen.until(async () => (await screen.there('working')) && (await screen.window.getByTestId('working-doing').textContent()) === words)
  }
  const asked: Item = { kind: 'user', value: 'hello' }
  store.apply([{ kind: 'reset', value: [asked] }])
  screen.renderer.flush()
  expect(await screen.there('working')).toBe(false)

  store.apply([{ kind: 'running', value: true }])
  await says([asked], 'Waiting for the model')
  expect(await screen.window.getByTestId('working-took').textContent()).toMatch(/^\d+\.\ds$/)
  await says([asked, { kind: 'thought', value: 'hm' }], 'Thinking')
  await says([asked, { kind: 'assistant', value: 'So' }], 'Writing')
  await says([asked, { kind: 'tool', value: tool }], 'Running repo overview')
  await says([asked, { kind: 'tool', value: tool }, { kind: 'approval', value: { id: 'a', title: 'Run it?', answer: null } }], 'Waiting for your approval')

  store.apply([{ kind: 'retry', value: [1, 4] }])
  await says([asked], "The model didn't answer, trying again (1 of 4)")
  store.apply([{ kind: 'retry', value: null }])
  await says([asked], 'Waiting for the model')
  await screen.until(async () => (await screen.window.getByTestId('working-took').textContent())?.match(/^[1-9]/) != null)

  store.apply([{ kind: 'running', value: false }])
  await screen.until(async () => !(await screen.there('working')))
  screen.unmount()
}, 120_000)
