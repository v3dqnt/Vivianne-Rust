// The recessed box what a tool call returned sits in, whatever its shape: a 30px header (what it is, what it is about, a
// word at the far end), the content with 14px beside it, and under it the notes the host added. Every view uses it, so
// an output, a listing, a file and a diff share one frame and one set of offsets. Nothing in it scrolls by itself: a long
// list shows its first rows and offers the rest (`Capped`), so there is no second scroll bar inside the page's.
import { useState, type ReactNode } from 'react'
import { PressButton } from './button'
import { radius, SECONDARY, useLook } from './theme'
import { LEADING, TYPE } from './typeset'

/** The inset of everything inside a well, and its header's height before scaling. */
export const WELL = { inset: 14, header: 30, foot: 12 } as const

export function Well({ label, tone, caption, aside, notes, testId, children }: {
  label: string
  /** `danger` for what failed. */
  tone?: 'plain' | 'danger'
  /** What it is about, beside the label: a path, a pattern. */
  caption?: string
  /** What stands at the far end of the header. */
  aside?: ReactNode
  /** Words under the content, from the host: how much there was, what was left out. */
  notes?: string[]
  testId?: string
  children: ReactNode
}) {
  const { colors, scale } = useLook()
  const words = { fontFamily: SECONDARY, fontSize: TYPE.label * scale, lineHeight: Math.round(TYPE.label * LEADING.label * scale) }
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, flexShrink: 0, width: '100%', overflow: 'hidden', borderRadius: radius.surface, backgroundColor: colors.recess }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: WELL.header * scale, paddingLeft: WELL.inset, paddingRight: 4 }}>
        <text style={{ ...words, color: tone === 'danger' ? colors.danger : colors.inkMuted, fontWeight: 500 }}>{label}</text>
        {caption && <text style={{ ...words, color: colors.inkSubtle, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0, flexShrink: 1 }}>{caption}</text>}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        {aside}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, paddingLeft: WELL.inset, paddingRight: WELL.inset, paddingBottom: WELL.foot }}>{children}</div>
      {notes && notes.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0, paddingLeft: WELL.inset, paddingRight: WELL.inset, paddingBottom: WELL.foot }}>
          {notes.map((note, at) => <text key={at} style={{ ...words, color: colors.inkSubtle }}>{note}</text>)}
        </div>
      )}
    </div>
  )
}

/** The first `limit` of a list, and a button for the rest. `noun` is what the rows are ("lines", "files"). */
export function Capped({ items, limit, noun, gap = 0 }: { items: ReactNode[]; limit: number; noun: string; gap?: number }) {
  const [all, setAll] = useState(false)
  const hidden = items.length - limit
  // A list barely over the limit is shown whole: a button to reveal one row costs more than the row.
  const more = hidden > 2
  const shown = all || !more ? items : items.slice(0, limit)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, flexShrink: 0, width: '100%' }}>
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, flexShrink: 0, width: '100%', gap }}>{shown}</div>
      {more && (
        <div style={{ display: 'flex', flexDirection: 'row', paddingTop: 6 }}>
          <PressButton kind="quiet" onPress={() => setAll(!all)}>{all ? 'Show fewer' : `Show all ${items.length} ${noun}`}</PressButton>
        </div>
      )}
    </div>
  )
}
