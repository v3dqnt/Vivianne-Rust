// One row's part of the commit graph. The lines straight through a row are one box; only a line that changes
// lane is a drawing, and there are few different ones, so each is made once.
import { memo } from 'react'
import type { GitCell } from '../../../bridge'
import { useLook } from '../../../ui/theme'

/** Between two lanes, and from the edge to the first. */
const LANE = 12
const EDGE = 10
const LINE = 1.5
const DOT = 8

/** The eight lane colours: the code colours, which are readable on the page in each mode (`typeset.test.ts`). */
const LANES = {
  dark: ['#7aa2f7', '#9ece6a', '#ff9e64', '#c4a5ff', '#2ac3de', '#f7768e', '#e0af68', '#73daca'],
  light: ['#1b44c4', '#14602a', '#964000', '#6d28d9', '#0a6280', '#a81f35', '#7d4400', '#0a635a'],
} as const

/** The furthest lane a row draws in. */
export const furthest = (cell: GitCell) => [...cell.through, ...cell.parents].reduce((most, [lane]) => Math.max(most, lane), cell.node)

export const graphWidth = (lanes: number) => EDGE * 2 + lanes * LANE

const curves = new Map<string, string>()

/** A line from the top left to the bottom of the box `across` wide, straight down at both ends. */
function curve(across: number, height: number, left: boolean): string {
  const key = `${across} ${height} ${left}`
  let made = curves.get(key)
  if (!made) {
    const from = left ? across + LINE : LINE
    const to = left ? LINE : across + LINE
    const width = across + LINE * 2
    made = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" fill="none"><path d="M${from} 0C${from} ${height * 0.6} ${to} ${height * 0.4} ${to} ${height}" stroke="#000" stroke-width="${LINE}"/></svg>`
    curves.set(key, made)
  }
  return made
}

/** The pieces of one row's graph, placed in the row itself. */
export const Graph = memo(function Graph({ cell, head, height }: {
  cell: GitCell
  /** This commit is what is checked out. */
  head: boolean
  height: number
}) {
  const { colors, dark } = useLook()
  const lanes = dark ? LANES.dark : LANES.light
  const colour = (at: number) => lanes[at % lanes.length]!
  const x = (lane: number) => EDGE + lane * LANE
  const middle = height / 2
  const below = cell.parents.find(([lane]) => lane === cell.node)
  // One line through the row when the commit's own lane keeps its colour, else a half each side.
  const whole = cell.joined && below !== undefined && lanes[below[1] % lanes.length] === lanes[cell.colour % lanes.length]
  const straight = whole ? [...cell.through, [cell.node, cell.colour] as const] : cell.through
  const half = (at: number, top: number) => (
    <div style={{ position: 'absolute', left: x(cell.node) - LINE / 2, top, width: LINE, height: middle, backgroundColor: colour(at) }} />
  )
  const dot = head ? DOT + 2 : DOT
  return (
    <>
      {straight.length > 0 && (
        // Every line through the row is a hard shadow of one empty box: laying out a box for each took most of a frame.
        <div style={{ position: 'absolute', left: 0, top: 0, width: LINE, height, boxShadow: straight.map(([lane, at]) => ({ offsetX: x(lane) - LINE / 2, offsetY: 0, blurRadius: 0, spreadRadius: 0, color: colour(at) })) }} />
      )}
      {!whole && cell.joined && half(cell.colour, 0)}
      {!whole && below && half(below[1], middle)}
      {cell.parents.map(([lane, at]) => {
        if (lane === cell.node) return null
        const across = Math.abs(lane - cell.node) * LANE
        return (
          <svg
            key={lane}
            source={curve(across, middle, lane < cell.node)}
            style={{ position: 'absolute', left: x(Math.min(lane, cell.node)) - LINE, top: middle, width: across + LINE * 2, height: middle, color: colour(at) }}
          />
        )
      })}
      <div style={{ position: 'absolute', left: x(cell.node) - dot / 2, top: middle - dot / 2, width: dot, height: dot, borderRadius: dot / 2, backgroundColor: head ? colors.canvas : colour(cell.colour), borderWidth: head ? 2 : 0, borderColor: colour(cell.colour) }} />
    </>
  )
})
