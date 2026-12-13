// The one layout grid every page sits on, the same one the website uses: 4 columns in a narrow window, 8 in a middle
// one, 12 in a wide one, inside a frame at most 1280 wide. Widths come from spans of it, never from loose numbers.
import { useWindowSize } from '@gpuix/react'

/** The widest a page's frame grows. */
export const FRAME = 1280

/** Where the column count changes, by window width. */
export const BREAK = { tablet: 720, desktop: 1100 } as const

export type Columns = 4 | 8 | 12

export interface Grid {
  columns: Columns
  /** Space between columns, and between the blocks of a page. */
  gutter: number
  /** Space between the frame and the window's edge. */
  margin: number
}

/** The grid for a window this wide. */
export function gridFor(width: number): Grid {
  if (width < BREAK.tablet) return { columns: 4, gutter: 16, margin: 16 }
  if (width < BREAK.desktop) return { columns: 8, gutter: 16, margin: 24 }
  return { columns: 12, gutter: 24, margin: 32 }
}

export function useGrid(): Grid {
  return gridFor(useWindowSize().width)
}

/** The 12-column desktop grid, which spans are measured on. */
const DESKTOP = gridFor(BREAK.desktop)
const COLUMN = (FRAME - 2 * DESKTOP.margin - 11 * DESKTOP.gutter) / 12

/**
 * The width `n` of the 12 desktop columns cover, gutters included: the most a block of that span may be. In a
 * narrower window the block simply fills what there is, which is how the grid drops columns.
 */
export function span(n: number): number {
  const cols = Math.max(1, Math.min(12, Math.round(n)))
  return Math.round(cols * COLUMN + (cols - 1) * DESKTOP.gutter)
}
