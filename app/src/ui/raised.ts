// How a card stands off the page: a lit top edge and a soft fall below in dark mode, a soft fall alone in light.
// Settings' cards, the marketplace's and Usage's all use it, so they sit at the same height.
import type { Look } from '../bridge'

export function raised(dark: Look['dark']) {
  return dark
    ? [
        { offsetX: 0, offsetY: 1, blurRadius: 0, spreadRadius: 0, color: '#ffffff0a', inset: true },
        { offsetX: 0, offsetY: 6, blurRadius: 18, spreadRadius: -4, color: '#00000073' },
      ]
    : [{ offsetX: 0, offsetY: 4, blurRadius: 14, spreadRadius: -4, color: '#1018281f' }]
}
