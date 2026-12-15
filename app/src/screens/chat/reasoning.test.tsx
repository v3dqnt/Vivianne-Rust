// The model's reasoning: its latest lines while it thinks, then one line that opens to all of it.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Chat } from './Chat'
import { standIn } from './standIn'
import { createThreadStore } from './store'

const KEY = 'sk-abcdefghij1234567890abcd'

test('while the model thinks its last four lines show; afterwards one line opens to all of it, masked', async () => {
  const store = createThreadStore(standIn().chat, async () => {})
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
      <Chat store={store} />
    </div>,
  )
  const thought = ['alpha', `bravo ${KEY}`, '', 'charlie', 'delta', 'echo', 'foxtrot'].join('\n')
  store.apply([{ kind: 'reset', value: [{ kind: 'user', value: 'q' }, { kind: 'thought', value: thought }] }, { kind: 'running', value: true }])
  await screen.shows('foxtrot')
  const said = async () => screen.window.getByTestId('thought-said-1').textContent()
  expect(await screen.window.getByTestId('thought-1').textContent()).toBe('Thinking')
  expect(await said()).toBe('charlie\ndelta\necho\nfoxtrot')

  await screen.press('thought-1')
  expect(await said()).toStartWith('alpha\n')
  expect(await said()).not.toContain(KEY)
  await screen.press('thought-1')

  store.apply([{ kind: 'running', value: false }])
  await screen.until(async () => !(await screen.there('thought-said-1')))
  expect(await screen.window.getByTestId('thought-1').textContent()).toMatch(/^(Reasoning|Thought for \d+ (second|minute)s?)$/)
  await screen.press('thought-1')
  expect(await said()).toStartWith('alpha\n')
  screen.unmount()
}, 120_000)
