// Superbot's own mark, as on the phone: a hexagon of 24 equal triangles (`src/logic/shards.ts` there, at rest). The
// inner hexagon is the brightest and the star round it the darkest, so the triangles read as triangles.
import { useLook } from './theme'

const LIGHT = [0.95, 0.34, 0.66] as const
const MID = 50
const REACH = 46
/** How much of its place a triangle fills: the rest is the gap between them. */
const FILLS = 0.9

type Point = readonly [number, number]

/** `fine` leaves the gaps out: under 20 pixels they only blur it. */
function draw(fine: boolean): string {
  const corner = (k: number, reach: number): Point => [MID + reach * Math.cos((k / 6 - 0.25) * Math.PI * 2), MID + reach * Math.sin((k / 6 - 0.25) * Math.PI * 2)]
  const one = (ring: 0 | 1 | 2, corners: Point[]) => {
    const [x, y] = [0, 1].map(axis => corners.reduce((sum, at) => sum + at[axis]!, 0) / 3) as [number, number]
    const size = fine ? 1 : FILLS
    const at = corners.map(([px, py]) => `${(x + (px - x) * size).toFixed(2)} ${(y + (py - y) * size).toFixed(2)}`)
    return `<path d="M${at.join('L')}Z" fill="#000" fill-opacity="${LIGHT[ring]}"/>`
  }
  const shards = Array.from({ length: 6 }, (_, k) => {
    const [a, b, p, q] = [corner(k, REACH), corner(k + 1, REACH), corner(k, REACH / 2), corner(k + 1, REACH / 2)]
    const m: Point = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]
    return one(0, [[MID, MID], p, q]) + one(1, [p, q, m]) + one(2, [p, a, m]) + one(2, [q, m, b])
  })
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">${shards.join('')}</svg>`
}

const WHOLE = draw(false)
const SMALL = draw(true)

export function SuperbotMark({ size = 16, color }: { size?: number; color?: string }) {
  const { colors } = useLook()
  return <svg source={size < 20 ? SMALL : WHOLE} style={{ width: size, height: size, flexShrink: 0, color: color ?? colors.ink }} />
}
