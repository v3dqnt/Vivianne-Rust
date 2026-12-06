// How things stand off the page: shadows, never an edge line. In dark mode a lit top edge does what a fall cannot
// show against a dark ground. Settings' cards, the marketplace's, Usage's and the chat's all draw from here.
import type { Look } from '../bridge'

const LIT = { offsetX: 0, offsetY: 1, blurRadius: 0, spreadRadius: 0, color: '#ffffff0f', inset: true }
const fall = (offsetY: number, blurRadius: number, spreadRadius: number, color: string) => ({ offsetX: 0, offsetY, blurRadius, spreadRadius, color })

/** A card on the page. */
export function raised(dark: Look['dark']) {
  return dark ? [LIT, fall(6, 18, -4, '#00000073')] : [fall(1, 3, 0, '#1018281a'), fall(4, 14, -4, '#1018281f')]
}

/** Something small: a bubble, a chip. */
export function soft(dark: Look['dark']) {
  return dark ? [LIT, fall(2, 8, -2, '#00000066')] : [fall(1, 4, 0, '#10182824')]
}

/** The message box, which stands highest on its page. */
export function lifted(dark: Look['dark']) {
  return dark ? [LIT, fall(2, 6, -1, '#00000066'), fall(14, 36, -8, '#000000a6')] : [fall(1, 4, 0, '#1018281f'), fall(14, 34, -10, '#10182833')]
}

/** A one-pixel line drawn by the shadow, for a box that is being typed into. */
export function ring(color: string) {
  return { offsetX: 0, offsetY: 0, blurRadius: 0, spreadRadius: 1, color }
}

/** What floats over the page: a menu, a box, a tip. */
export function floating(dark: Look['dark']) {
  return dark ? [{ ...LIT, color: '#ffffff17' }, fall(4, 12, -2, '#00000080'), fall(18, 44, -10, '#000000bf')] : [fall(2, 8, -1, '#10182826'), fall(18, 44, -12, '#10182840')]
}

/** The fill of a card: a step above the page in dark mode; in light mode the page's own white, set off by its fall. */
export function paper(look: Pick<Look, 'dark' | 'colors'>) {
  return look.dark ? look.colors.surface1 : look.colors.canvas
}

/** A well something is set down into: code, a nested list. */
export function sunk(dark: Look['dark']) {
  return [{ offsetX: 0, offsetY: 1, blurRadius: 4, spreadRadius: 0, color: dark ? '#00000073' : '#10182817', inset: true }]
}
