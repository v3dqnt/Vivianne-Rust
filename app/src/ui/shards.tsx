// Glass shards for the chat's working mark, after the site's liquid-chrome hero: sharp facets of polished metal that
// flow. A ring of kite-shaped shards whose tips lengthen and shorten on slow waves and whose angles drift, each lit
// from one end, so the light seems to run across the whole thing. What the agent is doing sets how it moves:
// thinking drifts slowly, running throws a bright shard round the ring, writing makes the tips pulse outward in
// turn, waiting is a half-closed bud that holds still and breathes. The renderer draws SVG from a string and nothing else turns, so each
// frame is a string, set by one timer per mark. Under reduced motion it holds one shape.
import { useLook } from './theme'
import { useClock } from './loader'

/** What the shards say: the agent is thinking, running a tool, writing, or waiting for the person. */
export type ShardState = 'thinking' | 'running' | 'writing' | 'waiting'

/** The metals the shards can be polished from. */
export type ShardLook = 'chrome' | 'ice' | 'iris' | 'gilt'

export const SHARD_LOOKS: ShardLook[] = ['chrome', 'ice', 'iris', 'gilt']
export const SHARD_STATES: ShardState[] = ['thinking', 'running', 'writing', 'waiting']

interface Metal {
  /** The dark and the bright end of a facet. */
  dark: string
  bright: string
  /** The shard that catches the light. */
  flare: string
}

const METAL: Record<ShardLook, Metal> = {
  chrome: { dark: '#2a2d34', bright: '#f2f4f7', flare: '#ffffff' },
  ice: { dark: '#14243d', bright: '#bfe6ff', flare: '#f2fbff' },
  iris: { dark: '#1f1840', bright: '#d9ccff', flare: '#fbf8ff' },
  gilt: { dark: '#3a2410', bright: '#ffe2a8', flare: '#fff6df' },
}

const FRAME = 33
const COUNT = 6
const TAU = Math.PI * 2

/** The marks are drawn on a 100 by 100 sheet, so `size` only scales them. */
const MID = 50
const REACH = 46

/** One shard's place for a frame: its corners, and the two ends it is lit between. */
interface Facet { points: string; x1: number; y1: number; x2: number; y2: number; flip: boolean; hot: number }

const ease = (x: number) => x * x * (3 - 2 * x)

/** How a state holds the shards at time `t`: how far they are joined into the sphere (a little past 1 is the overshoot of
 * a spring), how far they have drifted from the middle, how big they are, how far round they have turned, and which
 * one the light is on. */
function hold(state: ShardState, t: number) {
  const cycle = (period: number) => ((t / period) % 1 + 1) % 1
  const wave = (speed: number, phase: number) => 0.5 + 0.5 * Math.sin(t * speed + phase)
  if (state === 'thinking') {
    // Together and apart, slowly: the joining peaks mid-breath and swings a little past, then settles back.
    const x = cycle(4.6)
    const joined = ease(0.5 - 0.5 * Math.cos(x * TAU)) * 0.92 + 0.07 * Math.sin(x * TAU * 2) * Math.sin(x * Math.PI)
    return { joined, drift: 5 * Math.max(0, 1 - joined), size: 1, turn: 0.3 + t * 0.1, lead: (t * 0.5) % COUNT }
  }
  if (state === 'running') {
    // The sphere, held, breathing a little and turning, one wedge lit and the light running round it.
    return { joined: 0.94 + 0.06 * wave(1.5, 0), drift: 0, size: 0.97 + 0.03 * wave(2.2, 0), turn: 0.5 + t * 0.3, lead: (t * 2.2) % COUNT }
  }
  if (state === 'writing') {
    // Blades grow out one after another and fall back, none turning: the star blooms.
    return { joined: 0, drift: 0, size: 1, turn: 0.3, lead: (t * 1.2) % COUNT }
  }
  // Poised: half closed into a bud, held still, breathing slowly, the light drifting round it. Not scattered, so it
  // reads as waiting for you and not as coming apart.
  const breath = Math.sin(t * 1.2)
  return { joined: 0.6 + 0.07 * breath, drift: 0, size: 0.8 + 0.04 * breath, turn: 0.3, lead: (t * 0.4) % COUNT }
}

/** Where every shard stands at time `t`. Each is a blade that can lie two ways: loose, a long kite from near the middle
 * out to a tip, or joined, a wedge of a sphere so the six together are one faceted ball. Each shard follows the state a
 * moment behind the one before it, so a change runs round the ring like a ripple and does not happen all at once. */
function facets(state: ShardState, t: number): Facet[] {
  const wave = (speed: number, phase: number) => 0.5 + 0.5 * Math.sin(t * speed + phase)
  const out: Facet[] = []
  const now = hold(state, t)
  for (let i = 0; i < COUNT; i++) {
    const { joined, drift, size, turn } = hold(state, t - i * 0.09)
    const reach = REACH * size
    const wobble = (1 - Math.min(1, joined)) * 0.22 * Math.sin(t * 0.8 + i * 1.7)
    const base = (i / COUNT) * TAU + turn + wobble
    // The blade's length: its own wave, or in writing a swell that travels the ring.
    const grow = state === 'writing' ? 0.3 + 0.7 * ease(Math.max(0, Math.sin(t * 2.6 - i * 1.05))) : 0.5 + 0.42 * wave(state === 'waiting' ? 0.6 : 0.9, i * 0.95)
    const tip = reach * Math.min(1, grow)
    const half = 0.3 + 0.16 * wave(1.1, i * 2.3)
    const inner = 7 + 5 * wave(0.9, i * 1.3)
    const slice = Math.PI / COUNT
    // The loose kite and the joined wedge, point for point (a corner by the middle, then round the far edge), then blended.
    const loose = [
      [base + 0.9, inner * 0.7],
      [base - half, tip * 0.55],
      [base - half * 0.5, tip * 0.82],
      [base, tip],
      [base + half * 0.5, tip * 0.82],
      [base + half, tip * 0.55],
    ]
    const wedge = [
      [base, 1.5],
      [base - slice, reach],
      [base - slice / 2, reach],
      [base, reach],
      [base + slice / 2, reach],
      [base + slice, reach],
    ]
    const px = (k: number, axis: 0 | 1) => {
      const [la, lr] = loose[k]!
      const [ja, jr] = wedge[k]!
      const x = (1 - joined) * Math.cos(la!) * lr! + joined * Math.cos(ja!) * jr!
      const y = (1 - joined) * Math.sin(la!) * lr! + joined * Math.sin(ja!) * jr!
      const away = drift * (axis === 0 ? Math.cos(base) : Math.sin(base))
      return MID + (axis === 0 ? x : y) + away
    }
    const gap = Math.abs(((i - now.lead + COUNT * 2) % COUNT))
    out.push({
      points: [0, 1, 2, 3, 4, 5].map(k => `${px(k, 0).toFixed(1)},${px(k, 1).toFixed(1)}`).join(' '),
      x1: px(0, 0),
      y1: px(0, 1),
      x2: px(3, 0),
      y2: px(3, 1),
      // Facets alternate which end is bright, so neighbours read as planes turned to the light.
      flip: i % 2 === 0,
      hot: Math.max(0, 1 - Math.min(gap, COUNT - gap) / 1.3),
    })
  }
  return out
}

/** One layer of a frame as SVG source. The renderer tints an SVG with one colour and keeps only its alpha, so the
 * metal is stacked layers: the dark body whole, the bright body fading in along each shard, and the flare shard on top.
 * A layer's fade is a gradient in alpha, from clear at the dark end to solid at the bright one. */
export function shardLayer(layer: 'body' | 'light' | 'flare', state: ShardState, t: number): string {
  let defs = ''
  let body = ''
  facets(state, t).forEach((f, i) => {
    if (layer === 'flare' && f.hot <= 0.02) return
    if (layer === 'body') {
      body += `<polygon points="${f.points}" fill="#000"/>`
      return
    }
    const [from, to] = f.flip ? [0.1, 1] : [1, 0.1]
    const top = layer === 'flare' ? f.hot : 1
    defs += `<linearGradient id="g${i}" gradientUnits="userSpaceOnUse" x1="${f.x1.toFixed(1)}" y1="${f.y1.toFixed(1)}" x2="${f.x2.toFixed(1)}" y2="${f.y2.toFixed(1)}"><stop offset="0" stop-color="#000" stop-opacity="${(from * top).toFixed(2)}"/><stop offset="1" stop-color="#000" stop-opacity="${(to * top).toFixed(2)}"/></linearGradient>`
    // The edge: a thin line a little brighter than the face, so each facet has a sharp rim.
    body += `<polygon points="${f.points}" fill="url(#g${i})" stroke="#000" stroke-opacity="${(0.55 * top).toFixed(2)}" stroke-width="0.8" stroke-linejoin="miter"/>`
  })
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs>${defs}</defs>${body}</svg>`
}

/** A mark of shards, `size` across. */
export function Shards({ state = 'thinking', look = 'chrome', size = 20, testId }: { state?: ShardState; look?: ShardLook; size?: number; testId?: string }) {
  const { reducedMotion } = useLook()
  const now = useClock(FRAME)
  const t = reducedMotion ? 1.2 : now / 1000
  const metal = METAL[look]
  const layer = (kind: 'body' | 'light' | 'flare', color: string) => (
    <div style={{ position: 'absolute', left: 0, top: 0, width: size, height: size }}>
      <svg source={shardLayer(kind, state, t)} style={{ width: size, height: size, color }} />
    </div>
  )
  return (
    <div testId={testId} aria-hidden style={{ position: 'relative', width: size, height: size, flexShrink: 0 }}>
      {layer('body', metal.dark)}
      {layer('light', metal.bright)}
      {layer('flare', metal.flare)}
    </div>
  )
}
