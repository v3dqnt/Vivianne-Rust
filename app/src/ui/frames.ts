// What a screen costs to draw: the time the renderer took for each frame, over a still screen and over a scroll.
import type { mount } from './harness'

export interface Cost {
  p90Ms: number
  p99Ms: number
  maxMs: number
  frames: number
}

type Screen = Awaited<ReturnType<typeof mount>>

/** Draws `frames` frames (flushed one after another, as fast as they can go) and says how long they took. When `scroll`
 * is set, the wheel turns a little before each, so a long page is measured moving. */
export function frameCost(screen: Screen, frames = 120, scroll = false): Cost {
  const { renderer } = screen
  renderer.setDebugFrameOverlay('minimal')
  renderer.resetDebugFrameOverlayStats()
  const { width, height } = renderer.getWindowSize()
  for (let at = 0; at < frames; at++) {
    if (scroll) renderer.nativeSimulateScrollWheel(width / 2, height / 2, 0, at % 24 < 12 ? -40 : 40)
    renderer.flush()
  }
  const stats = renderer.getDebugFrameOverlayStats()
  return { p90Ms: stats.p90Ms ?? 0, p99Ms: stats.p99Ms ?? 0, maxMs: stats.maxMs ?? 0, frames: stats.samples }
}
