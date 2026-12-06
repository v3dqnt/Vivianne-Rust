// What appears over the page eases in: a few pixels and a fade. With motion reduced it only fades. The renderer's
// motion clock is stopped, so a picture can be taken of the first moment and of the last.
import { expect, test } from 'bun:test'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { useState, type ReactNode } from 'react'
import { Box } from './dialog'
import { PressButton } from './button'
import { mount } from './harness'
import { Menu } from './menu'
import { Clipped } from './text'

/** Where `what` stands the moment it appears and once it has arrived, and whether it looked the same both times. */
async function arrival(node: ReactNode, open: 'press' | 'hover', what: string, reducedMotion: boolean) {
  const screen = await mount(node, 500, 400, undefined, { reducedMotion })
  const folder = mkdtempSync(join(tmpdir(), 'viv-motion-'))
  const picture = (name: string) => {
    screen.renderer.flush()
    const file = join(folder, `${name}.png`)
    screen.renderer.captureScreenshot(file)
    return readFileSync(file).toString('base64')
  }
  // A first picture takes a moment to be drawn at all.
  await Bun.sleep(200)
  picture('before')
  // The window is shared with every other test: a clock left stopped would stop theirs.
  // The pointer is brought from elsewhere, so that arriving on something is noticed.
  screen.renderer.nativeSimulateMouseMove(490, 390)
  screen.renderer.clockPause()
  try {
    await screen[open]('from')
    await screen.until(() => screen.there(what))
    const y = async () => (await screen.window.getByTestId(what).bounds()).y
    const first = { y: await y(), looks: picture('first') }
    screen.renderer.clockFastForward(1000)
    const last = { y: await y(), looks: picture('last') }
    return { moved: Math.round(last.y - first.y), faded: first.looks !== last.looks }
  } finally {
    screen.renderer.clockResume()
    screen.unmount()
  }
}

const menu = (side: 'top' | 'bottom') => (
  <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'start', paddingTop: 150, paddingLeft: 40 }}>
    <Menu side={side} entries={[{ id: 'one', label: 'One', onPress: () => {} }]} trigger={press => <PressButton testId="from" onPress={press}>Open</PressButton>} />
  </div>
)

function BoxOnAPress() {
  const [open, setOpen] = useState(false)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'start' }}>
      <PressButton testId="from" onPress={() => setOpen(true)}>Open</PressButton>
      {open && (
        <Box title="A box" onClose={() => setOpen(false)}>
          <PressButton testId="in-box" onPress={() => {}}>Inside</PressButton>
        </Box>
      )}
    </div>
  )
}

const line = (
  <div testId="from" style={{ display: 'flex', flexDirection: 'column', width: 120, height: 20, flexShrink: 0, alignSelf: 'start', marginTop: 60, marginLeft: 40 }}>
    <Clipped>A line of words far too long for the room it is given here</Clipped>
  </div>
)

test('a menu fades in from the side of its button, and only fades with motion reduced', async () => {
  expect(await arrival(menu('bottom'), 'press', 'menu-one', false)).toEqual({ moved: 4, faded: true })
  expect(await arrival(menu('top'), 'press', 'menu-one', false)).toEqual({ moved: -4, faded: true })
  expect(await arrival(menu('bottom'), 'press', 'menu-one', true)).toEqual({ moved: 0, faded: true })
}, 120_000)

test('a box rises into the middle of the window, and only fades with motion reduced', async () => {
  expect(await arrival(<BoxOnAPress />, 'press', 'in-box', false)).toEqual({ moved: -8, faded: true })
  expect(await arrival(<BoxOnAPress />, 'press', 'in-box', true)).toEqual({ moved: 0, faded: true })
}, 120_000)

test('words under the pointer fade in where they stand', async () => {
  expect(await arrival(line, 'hover', 'whole', false)).toEqual({ moved: 0, faded: true })
}, 120_000)

function BoxThatChanges() {
  const [times, setTimes] = useState(0)
  return (
    <Box title="A box" onClose={() => {}}>
      <PressButton testId="again" onPress={() => setTimes(times + 1)}>{times < 0 ? 'Never' : 'Again'}</PressButton>
    </Box>
  )
}

test('what has arrived stays put when its contents change', async () => {
  const screen = await mount(<BoxThatChanges />, 500, 400)
  const folder = mkdtempSync(join(tmpdir(), 'viv-motion-'))
  const look = async (name: string) => {
    screen.renderer.flush()
    const file = join(folder, `${name}.png`)
    screen.renderer.captureScreenshot(file)
    return { y: (await screen.window.getByTestId('again').bounds()).y, looks: readFileSync(file).toString('base64') }
  }
  await Bun.sleep(200)
  screen.renderer.clockPause()
  try {
    // The first press leaves the button as every later one does.
    await screen.press('again')
    screen.renderer.clockFastForward(1000)
    const arrived = await look('arrived')
    await screen.press('again')
    expect(await look('changed')).toEqual(arrived)
  } finally {
    screen.renderer.clockResume()
    screen.unmount()
  }
}, 120_000)

test('right after one tip, the next is there at once and whole', async () => {
  const words = ['The first line of words, far too long for its room', 'The second line of words, far too long for its room']
  const screen = await mount(
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'start', gap: 60, paddingTop: 60, paddingLeft: 40 }}>
      {words.map((line, at) => (
        <div key={line} testId={`line-${at}`} style={{ display: 'flex', flexDirection: 'column', width: 120, height: 20, flexShrink: 0 }}>
          <Clipped testId={`words-${at}`}>{line}</Clipped>
        </div>
      ))}
    </div>,
    500,
    400,
  )
  const folder = mkdtempSync(join(tmpdir(), 'viv-motion-'))
  const picture = (name: string) => {
    screen.renderer.flush()
    const file = join(folder, `${name}.png`)
    screen.renderer.captureScreenshot(file)
    return readFileSync(file).toString('base64')
  }
  await Bun.sleep(200)
  screen.renderer.nativeSimulateMouseMove(490, 390)
  screen.renderer.flush()
  screen.renderer.clockPause()
  try {
    await screen.hover('line-0')
    await screen.until(() => screen.there('whole'))
    screen.renderer.clockFastForward(1000)
    await screen.hover('line-1')
    // Far sooner than the pointer has to rest for a first tip.
    await Bun.sleep(100)
    screen.renderer.flush()
    expect(await screen.there('whole')).toBe(true)
    const first = picture('first')
    screen.renderer.clockFastForward(1000)
    expect(picture('last')).toBe(first)
  } finally {
    screen.renderer.clockResume()
    screen.unmount()
  }
}, 120_000)
