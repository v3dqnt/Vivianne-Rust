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
  const press = async (testId: string) => {
    await until(() => there(testId))
    await window.getByTestId(testId).click()
    renderer.flush()
  }
  const type = async (testId: string, keys: string) => {
    await press(testId)
    renderer.simulateKeystrokes(keys)
    renderer.flush()
  }
  return { window, renderer, unmount, said, until, there, press, type, shows: (text: string) => until(() => said().includes(text)) }
}
