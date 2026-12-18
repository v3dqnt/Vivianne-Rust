// The picture of a live call: light that comes up out of the message box's top edge. Three veils of it rise and fall with
// how loud the call is, and the colour says who is heard: sea blues for the person, violet to coral for Vivianne,
// speaking or at work. While the
// call connects a spark runs out from the middle; while the agent works a slow swell crosses the edge.
// Pure: it steps a scene and paints it into a buffer, so the look is tested without a window.

export type Mood = 'connecting' | 'listening' | 'speaking' | 'working'

/** Which mood the call is in. Speaking is the voice being heard, not words being on screen. */
export function moodOf(ready: boolean, working: boolean, voice: boolean): Mood {
  if (!ready) return 'connecting'
  if (voice) return 'speaking'
  return working ? 'working' : 'listening'
}

/** What is on screen now. Everything moves toward what the call says, so no change of mood is a cut. */
export interface Scene {
  t: number
  /** 0 to 1 as the light first comes up. */
  rise: number
  loud: number
  /** 0 is the person's colours, 1 is Vivianne's. */
  voice: number
  connect: number
  work: number
}

export const still = (): Scene => ({ t: 0, rise: 0, loud: 0, voice: 0, connect: 1, work: 0 })

/** How far to go toward a target in `dt` seconds with a time constant of `tau`. The same at any frame rate. */
const toward = (from: number, to: number, dt: number, tau: number) => to + (from - to) * Math.exp(-dt / tau)

/** The scene `dt` seconds later. Loudness jumps up and settles slowly, as a voice does. */
export function step(s: Scene, mood: Mood, level: number, dt: number): Scene {
  const loud = mood === 'listening' || mood === 'speaking' ? Math.min(1, Math.max(0, level)) : 0
  return {
    t: s.t + dt,
    rise: toward(s.rise, 1, dt, 0.28),
    loud: toward(s.loud, loud, dt, loud > s.loud ? 0.045 : 0.22),
    voice: toward(s.voice, mood === 'speaking' || mood === 'working' ? 1 : 0, dt, 0.3),
    connect: toward(s.connect, mood === 'connecting' ? 1 : 0, dt, 0.25),
    work: toward(s.work, mood === 'working' ? 1 : 0, dt, 0.35),
  }
}

/** The veils, back to front: how wide their swells are, how fast they drift, how tall they stand. */
const VEILS = [
  { wide: 11, drift: 1.1, fine: 37, flow: 2.9, at: 0.4, tall: 1 },
  { wide: 16, drift: -1.5, fine: 49, flow: -3.7, at: 2.1, tall: 0.84 },
  { wide: 22, drift: 1.9, fine: 61, flow: 4.6, at: 4.2, tall: 0.66 },
] as const

/** How tall veil `k` stands at `u` (0 to 1 along the edge), 0 to 1. It is nothing at both ends, so the light grows out of
 *  the box's edge and never stops short in the air. */
export function heightAt(k: number, u: number, s: Scene): number {
  const v = VEILS[k]!
  const ends = Math.sin(Math.PI * u) ** 0.9
  const swell = 0.5 + 0.5 * Math.sin(u * v.wide + s.t * v.drift + v.at)
  // Two ripples that beat against each other: peaks come and go along the edge and are never a plain repeating wave.
  const fine = 0.5 + 0.28 * Math.sin(u * v.fine - s.t * v.flow * 1.6 + v.at) + 0.22 * Math.sin(u * v.fine * 1.73 + s.t * v.flow)
  const talk = (0.09 + 0.06 * Math.sin(s.t * 1.3 + v.at)) * (0.5 + swell) + s.loud ** 0.75 * (0.18 + 1.1 * swell * swell) * (0.45 + 0.65 * fine * fine)
  const at = 0.5 - 0.42 * Math.cos(s.t * 1.5 - k * 0.22)
  const cross = 0.1 + 0.62 * Math.exp(-((u - at) ** 2) / 0.018)
  const out = ((s.t * 0.75 - k * 0.06) % 1) * 0.5
  const spark = 0.04 + 0.46 * Math.exp(-((Math.abs(u - 0.5) - Math.max(0, out)) ** 2) / 0.0016) * (1 - out * 1.6)
  const calm = Math.max(0, 1 - s.connect - s.work)
  return Math.min(1, s.rise * ends * v.tall * (talk * calm + cross * s.work + spark * s.connect))
}

type Rgb = readonly [number, number, number]
/** Colours along the edge; they drift and wrap, so each list ends where it can begin again. */
const PERSON: readonly Rgb[] = [[64, 224, 208], [72, 160, 255], [112, 118, 255], [64, 190, 255]]
const VIVIANNE: readonly Rgb[] = [[132, 104, 255], [214, 88, 246], [255, 104, 150], [255, 164, 104]]

function along(list: readonly Rgb[], at: number, channel: 0 | 1 | 2): number {
  const p = (((at % 1) + 1) % 1) * list.length
  const i = Math.floor(p) % list.length
  const f = p - Math.floor(p)
  const e = f * f * (3 - 2 * f)
  return list[i]![channel] * (1 - e) + list[(i + 1) % list.length]![channel] * e
}

/** The colour of veil `k` at `u`. */
export function colourAt(k: number, u: number, s: Scene): [number, number, number] {
  const at = u * 0.62 + k * 0.17 + s.t * 0.045
  return [0, 1, 2].map(c => along(PERSON, at, c as 0 | 1 | 2) * (1 - s.voice) + along(VIVIANNE, at, c as 0 | 1 | 2) * s.voice) as [number, number, number]
}

/** The light at each half pixel from a crest: a soft glow, and the bright thread of the crest itself. */
const NEAR = 17
const GLOW = Float32Array.from({ length: NEAR * 4 }, (_, i) => 0.32 * Math.exp(-i / 4 / 4.5) * Math.min(1, (NEAR - i / 4) / 5))
const CREST = Float32Array.from({ length: NEAR * 4 }, (_, i) => Math.max(0, 1 - i / 4 / 1.5))

/** Paints the scene into `out`, `width` by `height` pixels of blue, green, red and straight alpha. The last row is the one
 *  that touches the box. On a light page the crests are not whitened: they would vanish. */
export function paint(out: Uint8Array, width: number, height: number, s: Scene, dark: boolean): void {
  const reach = height - NEAR
  const over = 1 / (width - 1)
  const tops = VEILS.map((_, k) => Float32Array.from({ length: width + 1 }, (_, x) => heightAt(k, Math.min(1, x * over), s) * reach))
  const column = new Float32Array(height * 4)
  const bright = dark ? 0.45 : 0
  out.fill(0)
  for (let x = 0; x < width; x++) {
    const u = x * over
    const ends = Math.min(1, Math.sin(Math.PI * u) * 2.4) * s.rise
    let used = 0
    for (let k = 0; k < VEILS.length; k++) {
      const h = tops[k]![x]!
      const slope = tops[k]![x + 1]! - h
      const across = 4 / Math.sqrt(1 + slope * slope)
      const [r, g, b] = colourAt(k, u, s)
      const end = Math.min(height, Math.ceil(h + NEAR))
      if (end > used) {
        column.fill(0, used * 4, end * 4)
        used = end
      }
      for (let up = 0; up < end; up++) {
        const below = h - up
        const at = Math.round(Math.abs(below) * across)
        const near = at < GLOW.length
        const crest = near ? CREST[at]! : 0
        // The veil is brightest just under its crest and thins out toward the box; above the crest only a glow is left.
        const q = up / (h + 1)
        const a = ((below > 0 ? 0.07 + 0.36 * q * q : 0) + (near ? GLOW[at]! : 0) + crest * 0.85) * ends
        if (a === 0) continue
        const white = crest * bright
        const o = up * 4
        column[o] = column[o]! + (b + (255 - b) * white) * a
        column[o + 1] = column[o + 1]! + (g + (255 - g) * white) * a
        column[o + 2] = column[o + 2]! + (r + (255 - r) * white) * a
        column[o + 3] = column[o + 3]! + a
      }
    }
    for (let up = 0; up < used; up++) {
      const c = up * 4
      const a = column[c + 3]!
      if (a <= 0) continue
      const o = ((height - 1 - up) * width + x) * 4
      out[o] = column[c]! / a
      out[o + 1] = column[c + 1]! / a
      out[o + 2] = column[c + 2]! / a
      // Gone by the top row, however steep the peak: the picture itself must not show.
      out[o + 3] = Math.min(1, a) * Math.min(1, (height - 1 - up) / 8) * 255
    }
  }
}
