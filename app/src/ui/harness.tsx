// For tests: one screen drawn offscreen, with the waiting and pressing every screen's test needs.
import type { ReactNode } from 'react'
import type { KeyEvent } from '@gpuix/react'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import type { Look } from '../bridge'
import { Surface, ThemeProvider } from './theme'

export async function mount(node: ReactNode, width = 1100, height = 800, window_?: { onKeyDown: (event: KeyEvent) => void }, system?: Partial<Look>) {
  const { render, renderer, unmount } = createTestRoot({ width, height, ...window_ })
  render(
    <ThemeProvider system={system}>
      <Surface>{node}</Surface>
    </ThemeProvider>,
  )
  const window = await connectTest(renderer)
  const said = () => [...renderer.getAllText(), ...renderer.getPaintedText()].join('\n')
  const until = async (done: () => boolean | Promise<boolean>) => {
    const end = Date.now() + 20_000
    for (;;) {
      renderer.flush()
      if (await done()) return
      if (Date.now() > end) throw new Error(`timed out: ${said()}`)
      await Bun.sleep(30)
    }
  }
  const there = async (testId: string) => (await window.getByTestId(testId).count()) > 0
  /** Where the middle of what `testId` names is, after scrolling to it if it lies out of sight. A test file's own
   * window size holds only when it runs alone: in a whole run the first window made fixes it for all. */
  const reveal = async (testId: string) => {
    await until(() => there(testId))
    const painted = () => window.getByTestId(testId).bounds().catch(() => null)
    // A block of a virtual list that is out of sight is in the tree but has no place yet: scroll down, then up, until it has.
    const { width: across, height } = renderer.getWindowSize()
    let first = await painted()
    for (const by of [-height / 2, height / 2]) {
      for (let tries = 0; !first && tries < 60; tries++) {
        renderer.nativeSimulateScrollWheel(across / 2, height / 2, 0, by)
        renderer.flush()
        await Bun.sleep(5)
        first = await painted()
      }
    }
    const middle = async () => {
      const box = await window.getByTestId(testId).bounds()
      return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
    }
    const at = await middle()
    if (at.y >= 0 && at.y <= height) return at
    renderer.nativeSimulateScrollWheel(at.x, height / 2, 0, height / 2 - at.y)
    renderer.flush()
    return middle()
  }
  const press = async (testId: string) => {
    await reveal(testId)
    await window.getByTestId(testId).click()
    renderer.flush()
  }
  const type = async (testId: string, keys: string) => {
    await press(testId)
    renderer.simulateKeystrokes(keys)
    renderer.flush()
  }
  /** Puts the pointer on the middle of what `testId` names. */
  const hover = async (testId: string) => {
    const at = await reveal(testId)
    renderer.nativeSimulateMouseMove(at.x, at.y)
    renderer.flush()
  }
  return { window, renderer, unmount, said, until, there, press, type, hover, shows: (text: string) => until(() => said().includes(text)) }
}
