// A plan waiting for the person's word, over a stand-in conversation that says one is ready.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

test('a finished plan is framed and can be approved, or sent back to be changed', async () => {
  const { chat, asked } = standIn()
  let ready = true
  const store = createThreadStore({ ...chat, planReady: () => ready }, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
    900,
    900,
  )
  store.apply([{ kind: 'reset', value: [{ kind: 'assistant', value: 'An earlier reply.' }, { kind: 'user', value: 'plan it' }, { kind: 'assistant', value: 'First read the parser.' }] }])
  for (const words of ['Plan, waiting for your approval', 'First read the parser.', 'Approve and carry it out', 'Keep planning', 'Nothing has been changed yet.']) await screen.shows(words)
  // Only the last reply is the plan.
  expect([await screen.there('plan-0'), await screen.there('plan-2')]).toEqual([false, true])

  await screen.press('plan-more')
  expect(store.snapshot().draft).toBe('Change the plan: ')
  screen.renderer.simulateKeystrokes('x')
  await screen.until(() => store.snapshot().draft === 'Change the plan: x')

  await screen.press('plan-approve')
  expect(asked).toEqual([['approvePlan', 'medium']])
  ready = false
  store.apply([{ kind: 'running', value: true }])
  await screen.until(async () => !(await screen.there('plan-approve')))
  screen.unmount()
}, 120_000)
