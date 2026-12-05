// What shows words under the pointer must not take the press away from what it wraps.
import { expect, test } from 'bun:test'
import { IconButton, Row } from './button'
import { mount } from './harness'
import { Clipped } from './text'

test('an icon button and a row with a cut-off line are still pressed, and say themselves on resting', async () => {
  const pressed: string[] = []
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', width: 300, padding: 40, gap: 8 }}>
      <IconButton testId="icon" icon="chart" label="Usage" onPress={() => pressed.push('icon')} />
      <Row testId="row" label="A row" onPress={() => pressed.push('row')}>
        <div testId="line" style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Clipped>A line of words</Clipped>
        </div>
      </Row>
    </div>,
  )
  await screen.press('icon')
  await screen.press('line')
  expect(pressed).toEqual(['icon', 'row'])
  await screen.hover('icon')
  await screen.shows('Usage')
  screen.unmount()
})
