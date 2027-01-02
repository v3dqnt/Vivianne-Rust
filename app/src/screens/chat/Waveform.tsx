// The light over the message box while a live call runs (`wave.ts` paints it). It sends its own pixels to the renderer, so a
// frame costs React nothing and the message box is not drawn again.
import { useEffect, useRef } from 'react'
import type { ImgInstance } from '@gpuix/react'
import { radius, useLook } from '../../ui/theme'
import { moodOf, paint, step, still } from './wave'
import type { Loud } from './voice'

const WIDE = 640
const HIGH = 84
const FRAME = 1000 / 60

export interface Loudness {
  snapshot(): Loud
  subscribe(listener: () => void): () => void
}

/** How far up the light can reach, before the text scale. */
export const REACH = 56

export function Waveform({ ready, working, loudness }: { ready: boolean; working: boolean; loudness: Loudness }) {
  const { reducedMotion, dark, scale } = useLook()
  const img = useRef<ImgInstance>(null)
  const call = useRef({ ready, working })
  call.current = { ready, working }
  const scene = useRef(still())

  useEffect(() => {
    const pixels = new Uint8Array(WIDE * HIGH * 4)
    const show = () => {
      paint(pixels, WIDE, HIGH, scene.current, dark)
      img.current?.setImagePixels(WIDE, HIGH, pixels, { format: 'bgra' })
    }
    const mood = () => moodOf(call.current.ready, call.current.working, loudness.snapshot().voice)
    if (reducedMotion) {
      // One still picture per mood: the colour still says who is heard, and nothing moves.
      let shown = ''
      const settle = () => {
        const now = mood()
        if (now === shown) return
        shown = now
        scene.current = { ...step(still(), now, 0.35, 10), t: 1.2 }
        show()
      }
      settle()
      const turn = setInterval(settle, 250)
      return () => clearInterval(turn)
    }
    let last = performance.now()
    const frame = () => {
      const now = performance.now()
      // A long pause (the machine slept) must not throw the light across the box.
      scene.current = step(scene.current, mood(), loudness.snapshot().level, Math.min(0.1, (now - last) / 1000))
      last = now
      show()
    }
    frame()
    const turn = setInterval(frame, FRAME)
    return () => clearInterval(turn)
  }, [reducedMotion, dark, loudness])

  // Between the round corners only: that is where the box's edge is straight. One pixel over the edge, so they touch.
  return (
    <div testId="live-wave" aria-hidden style={{ position: 'absolute', left: radius.composer, right: radius.composer, top: 1 - REACH * scale, height: REACH * scale, display: 'flex' }}>
      <img ref={img} objectFit="fill" style={{ width: '100%', height: REACH * scale }} />
    </div>
  )
}
