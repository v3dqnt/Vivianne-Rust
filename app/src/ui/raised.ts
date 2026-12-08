// How things stand off the page, as in `DESIGN.md`: flat, a hairline where an edge is needed, a shadow only for what floats. Settings' cards, the marketplace's, Usage's and the chat's all draw from here.
import type { Look } from '../bridge'

const fall = (offsetY: number, blurRadius: number, spreadRadius: number, color: string) => ({ offsetX: 0, offsetY, blurRadius, spreadRadius, color })

/** A one-pixel line drawn by the shadow, for a box that is being typed into. */
export function ring(color: string) {
  return { offsetX: 0, offsetY: 0, blurRadius: 0, spreadRadius: 1, color }
}

/** A card on the page: flat in the dark, one soft fall in the light. */
export function raised(dark: Look['dark']) {
  return dark ? [] : [fall(1, 2, 0, '#18181b0f'), fall(2, 8, -4, '#18181b14')]
}

/** Something small: a bubble, a chip. */
export function soft(dark: Look['dark']) {
  return dark ? [] : [fall(1, 2, 0, '#18181b0f')]
}

/** The message box: a hairline in the dark and no shadow; a light one in the light. */
export function lifted(dark: Look['dark']) {
  return dark ? [ring('#ffffff0d')] : [fall(1, 2, 0, '#18181b0f'), fall(14, 34, -20, '#18181b33')]
}

/** What floats over the page: a menu, a box, a tip. A hairline, and a long soft fall. */
export function floating(dark: Look['dark']) {
  return dark
    ? [ring('#ffffff0f'), fall(8, 24, -14, '#00000075')]
    : [ring('#18181b12'), fall(2, 6, 0, '#18181b12'), fall(24, 56, -30, '#18181b3d')]
}

/** The fill of a card: a step above the page in dark mode; in light mode the page's own white, set off by its fall. */
export function paper(look: Pick<Look, 'dark' | 'colors'>) {
  return look.dark ? look.colors.surface1 : look.colors.canvas
}

/** A well something is set down into: code, a nested list. A hairline edge. */
export function sunk(dark: Look['dark']) {
  return [ring(dark ? '#ffffff1a' : '#18181b1a')]
}
