// The list row every screen shares: the keyboard moves along a list, and cut-off words can still be read whole.
import { expect, test } from 'bun:test'
import { Row } from './button'
import { mount } from './harness'
import { Clipped } from './text'

test('Up and Down move along a list of rows, and Enter presses the one reached', async () => {
  const pressed: string[] = []
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', width: 300 }}>
      {['one', 'two', 'three'].map(name => <Row key={name} testId={name} label={name} onPress={() => pressed.push(name)}><text>{name}</text></Row>)}
    </div>,
  )
  await screen.press('one')
  for (const keys of ['down', 'enter', 'down', 'enter', 'up', 'enter']) screen.renderer.simulateKeystrokes(keys)
  await screen.until(() => pressed.length === 4)
  expect(pressed).toEqual(['one', 'two', 'three', 'two'])
  screen.unmount()
}, 120_000)

test('a line cut off with an ellipsis says the whole of itself under the pointer', async () => {
  const whole = 'a title far too long for the little room that this list has for it'
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', width: 120 }}>
      <Clipped>{whole}</Clipped>
    </div>,
  )
  screen.renderer.flush()
  expect(await screen.there('whole')).toBe(false)
  screen.renderer.nativeSimulateMouseMove(40, 8)
  await screen.until(() => screen.there('whole'))
  expect(await screen.window.getByTestId('whole').textContent()).toBe(whole)
  screen.renderer.nativeSimulateMouseMove(600, 600)
  await screen.until(async () => !(await screen.there('whole')))
  screen.unmount()
}, 120_000)
