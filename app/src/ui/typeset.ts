// The type of the conversation, in one place: the reading size and rhythm of a reply, its headings, its code. The rules
// it follows: body text at 14.5px on a 1.52 line, so a line of the column (about 70 characters) reads without effort; headings
// a third of a step apart (1.2 and under, a chat is not a page), tighter lines as they grow; code a step under the body,
// on a 1.55 line, because a monospace face looks larger at the same size; a gap between blocks of about one line.
import type { GpuixMetrics, SyntaxTheme } from '@gpuix/react'

/** The sizes of text, in px at the normal interface size. Every size the conversation draws is one of these; `label` is
 * the smallest (nothing is set under 12), `code` is a step under the body because a monospace face looks larger. */
export const TYPE = { label: 12.5, small: 13.5, body: 14.5, large: 16, title: 26, code: 13.5 } as const

/** The line a size is set on, as a multiple of it: tight for the largest, looser for running words. */
export const LEADING = { label: 1.25, small: 1.5, body: 1.52, large: 1.4, title: 1.2, code: 1.6 } as const

/** Characters on a line of running words, at most. A reply reads best between 45 and 75; the column is wider than that
 * for cards and code, which are not read as lines. */
export const MEASURE = 72

/** The width of `MEASURE` characters of a reply, at an average advance of half the size. */
export const measure = (bodySize: number) => Math.round(bodySize * 0.5 * MEASURE)

export interface Fit {
  /** The window is narrow: type and gaps give a little back so a line still holds enough words. */
  narrow: boolean
  scale: number
  compact: boolean
}

/** Narrower than this a window is "narrow". The sidebar takes a share of it, so this is not a phone's width. */
export const NARROW = 820

/** Sizes of the markdown element, from the look's scale and the window. */
export function mdMetrics({ narrow, scale, compact }: Fit): GpuixMetrics {
  const body = (narrow ? 14 : TYPE.body) * scale
  const line = Math.round(body * 1.52)
  return {
    mdTextSize: body,
    mdLineHeight: line,
    mdBlockGap: (compact ? 8 : narrow ? 10 : 12) * scale,
    // h1, h2, h3, h4 to h6. A heading in a reply is a signpost: it is not larger than twice the body.
    mdHeadingSizes: [1.38, 1.24, 1.1, 1].map(step => Math.round(body * step * 10) / 10),
    mdHeadingLineHeights: [1.3, 1.3, 1.4, 1.5].map((step, at) => Math.round(body * [1.38, 1.24, 1.1, 1][at]! * step)),
    mdTableCellPadding: 7 * scale,
    mdTableMinColumnWidth: 72 * scale,
    mdInlineCodeRadius: 5,
    mdCodePaddingX: 13 * scale,
    mdCodePaddingY: 11 * scale,
    mdCodeRadius: 12,
    mdCodeHeaderPaddingY: 6 * scale,
    mdCodeHeaderTextSize: 12 * scale,
    codeTextSize: TYPE.code * scale,
    codeLineHeight: Math.round(TYPE.code * LEADING.code * scale),
  }
}

/** Code type size and line, for a block drawn on its own. */
export function codeType(scale: number) {
  return { fontSize: TYPE.code * scale, lineHeight: Math.round(TYPE.code * LEADING.code * scale) }
}

/** Colours for code, each at least 4.5:1 on the page's recess in its mode (`typeset.test.ts` checks it). */
export function syntaxFor(dark: boolean): SyntaxTheme {
  return dark
    ? {
        comment: '#8e92a4', keyword: '#c4a5ff', string: '#9ece6a', stringSpecial: '#73daca', escape: '#89ddff', number: '#ff9e64',
        boolean: '#ff9e64', typeName: '#2ac3de', typeBuiltin: '#2ac3de', constructor: '#7dcfff', function: '#7aa2f7', functionBuiltin: '#7aa2f7',
        macroName: '#7aa2f7', property: '#7dcfff', constant: '#ff9e64', variable: '#e3e5ee', variableSpecial: '#ffb3c1', parameter: '#e0af68',
        operator: '#89ddff', punctuation: '#a9b1d6', tag: '#f7768e', attribute: '#e0af68', label: '#e0af68', invalid: '#ff6b6b',
      }
    : {
        comment: '#586174', keyword: '#6d28d9', string: '#14602a', stringSpecial: '#0a635a', escape: '#0a6280', number: '#964000',
        boolean: '#964000', typeName: '#0b5a69', typeBuiltin: '#0b5a69', constructor: '#0a5680', function: '#1b44c4', functionBuiltin: '#1b44c4',
        macroName: '#1b44c4', property: '#0a5680', constant: '#964000', variable: '#1f2430', variableSpecial: '#9a2644', parameter: '#7d4400',
        operator: '#0a6280', punctuation: '#464f5c', tag: '#a81f35', attribute: '#7d4400', label: '#7d4400', invalid: '#b42318',
      }
}
