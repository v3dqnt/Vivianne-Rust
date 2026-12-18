// The light over the message box: who is heard sets its colour, how loud sets its height, and it never has a hard edge.
import { expect, test } from 'bun:test'
import { colourAt, heightAt, moodOf, paint, step, still, type Mood, type Scene } from './wave'

const after = (mood: Mood, level: number, seconds: number, from: Scene = still()) => {
  let s = from
  for (let i = 0; i < seconds * 60; i++) s = step(s, mood, level, 1 / 60)
  return s
}
const tallest = (s: Scene) => Math.max(...Array.from({ length: 101 }, (_, i) => heightAt(0, i / 100, s)))

test('the mood is the voice while it is heard, the agent while it works, and the person otherwise', () => {
  expect(moodOf(false, true, true)).toBe('connecting')
  expect(moodOf(true, true, true)).toBe('speaking')
  expect(moodOf(true, true, false)).toBe('working')
  expect(moodOf(true, false, false)).toBe('listening')
})

test('it stands taller the louder the call is, and is low but there in a silence', () => {
  const quiet = tallest(after('listening', 0, 3))
  expect(quiet).toBeGreaterThan(0.02)
  expect(tallest(after('listening', 1, 3))).toBeGreaterThan(quiet * 3)
})

test('it ends in nothing at both corners in every mood', () => {
  for (const mood of ['connecting', 'listening', 'speaking', 'working'] as const) {
    const s = after(mood, 1, 2)
    for (const k of [0, 1, 2]) for (const u of [0, 1]) expect(heightAt(k, u, s)).toBeCloseTo(0, 5)
  }
})

test('the person is blue and Vivianne is warm', () => {
  const [pr, , pb] = colourAt(0, 0.5, after('listening', 1, 3))
  const [vr, vg] = colourAt(0, 0.5, after('speaking', 1, 3))
  expect(pb).toBeGreaterThan(pr)
  expect(vr).toBeGreaterThan(vg)
})

test('loudness rises fast, falls slowly, and goes as far in the same time at any frame rate', () => {
  const up = after('listening', 1, 0.1)
  expect(up.loud).toBeGreaterThan(0.8)
  expect(after('listening', 0, 0.1, up).loud).toBeGreaterThan(0.4)
  expect(step(still(), 'listening', 1, 0.1).loud).toBeCloseTo(after('listening', 1, 0.1).loud, 5)
})

test('the picture has colour, and no edge at its top or its corners', () => {
  const [w, h] = [200, 84]
  const out = new Uint8Array(w * h * 4)
  paint(out, w, h, after('speaking', 1, 3), true)
  const alpha = (x: number, y: number) => out[(y * w + x) * 4 + 3]!
  for (let x = 0; x < w; x++) expect(alpha(x, 0)).toBe(0)
  for (let y = 0; y < h; y++) {
    expect(alpha(0, y)).toBeLessThan(4)
    expect(alpha(w - 1, y)).toBeLessThan(4)
  }
  const o = ((h - 4) * w + w / 2) * 4
  expect(alpha(w / 2, h - 4)).toBeGreaterThan(40)
  expect(Math.max(out[o]!, out[o + 1]!, out[o + 2]!) - Math.min(out[o]!, out[o + 1]!, out[o + 2]!)).toBeGreaterThan(40)
})
