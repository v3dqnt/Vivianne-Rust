// A button's list of choices, floating from it. Escape or a press elsewhere closes it.
import { useState, type ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { Floating, useOpener } from './floating'
import { Icon } from './icon'
import { radius, useLook } from './theme'

export type MenuEntry =
  | { id: string; label: string; checked?: boolean; onPress: () => void }
  /** Words that name or explain the choices beside them; nothing to press. */
  | { heading: string }
  | 'separator'

export function Menu({ entries, trigger, grow, shrink, side = 'bottom', align = 'start', wide }: {
  /** Where the list floats: over a button that sits at the bottom of the window. */
  side?: 'top' | 'bottom'
  /** Which edge of the button the list lines up with. */
  align?: 'start' | 'end'
  /** For choices that explain themselves in a sentence. */
  wide?: boolean
  entries: MenuEntry[]
  /** Takes the room left beside it, and gives all of it to the button. */
  grow?: boolean
  /** Gives way when the room is short: the button's words are cut with an ellipsis. */
  shrink?: boolean
  /** The button that opens it: give it `press`. */
  trigger: (press: () => void, open: boolean) => ReactNode
}) {
  const { colors, scale } = useLook()
  const [open, setOpen] = useState(false)
  const opener = useOpener(open, setOpen)
  // Room is kept for the check mark only in a list that has one.
  const marks = entries.some(entry => entry !== 'separator' && 'checked' in entry && entry.checked !== undefined)
  const inset = 8 * scale + (marks ? 16 * scale : 0)
  const words = { color: colors.ink, fontSize: 13.5 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 } as const
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', alignItems: grow || shrink ? 'stretch' : 'start', flexGrow: grow ? 1 : 0, flexShrink: shrink ? 1 : undefined, minWidth: 0 }}>
      {trigger(opener.press, open)}
      {open && (
        <Floating role="menu" side={side} align={align} gap={2 * scale} minWidth={128 * scale} maxWidth={wide ? 640 : 360} onEscape={() => setOpen(false)} onOutside={opener.outside}>
          {entries.map((entry, at) =>
            entry === 'separator' ? (
              <div key={at} style={{ height: 1, flexShrink: 0, marginTop: 2, marginBottom: 2, marginLeft: -4, marginRight: -4, backgroundColor: colors.hairline }} />
            ) : 'heading' in entry ? (
              <div key={at} style={{ display: 'flex', alignItems: 'center', flexShrink: 0, minHeight: 26 * scale, paddingLeft: inset, paddingRight: 8 * scale }}>
                <text style={{ ...words, color: colors.inkMuted }}>{entry.heading}</text>
              </div>
            ) : (
              <Button
                key={entry.id}
                testId={`menu-${entry.id}`}
                aria-label={entry.label}
                aria-selected={entry.checked}
                onClick={() => {
                  setOpen(false)
                  entry.onPress()
                }}
                style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 * scale, minHeight: 26 * scale, paddingLeft: 8 * scale, paddingRight: 8 * scale, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
              >
                {marks && (
                  <div style={{ display: 'flex', width: 12 * scale, flexShrink: 0 }}>{entry.checked && <Icon name="check" color={colors.ink} size={12 * scale} />}</div>
                )}
                <text style={words}>{entry.label}</text>
              </Button>
            ),
          )}
        </Floating>
      )}
    </div>
  )
}
