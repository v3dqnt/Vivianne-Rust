// The busy mark turns, unless the system asks for things to hold still.
import { expect, test } from 'bun:test'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from './harness'
import { Spinner } from './spinner'

/** How many different pictures the mark shows over a good part of one turn. */
async function pictures(reducedMotion: boolean) {
  // A colour that shows on a dark ground and a light one: another test may have chosen either.
  const screen = await mount(<Spinner color="#ff0000" size={40} />, 80, 80, undefined, { reducedMotion })
  const folder = mkdtempSync(join(tmpdir(), 'viv-spin-'))
  const seen = new Set<string>()
  const look = async () => {
    await Bun.sleep(150)
    screen.renderer.flush()
    const file = join(folder, `${seen.size}.png`)
    screen.renderer.captureScreenshot(file)
    seen.add(readFileSync(file).toString('base64'))
  }
  // The first picture takes a moment to be drawn at all.
  await look()
  seen.clear()
  for (let at = 0; at < 4; at++) await look()
  // On a busy machine a turn can be late: a moving mark is given longer to show a second picture.
  for (let at = 0; !reducedMotion && seen.size < 2 && at < 40; at++) await look()
  screen.unmount()
  return seen.size
}

test('the busy mark turns, and stands still when motion is reduced', async () => {
  expect(await pictures(false)).toBeGreaterThan(1)
  expect(await pictures(true)).toBe(1)
}, 120_000)
