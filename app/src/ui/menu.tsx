// A button's list of choices, floating under it. Escape or a press elsewhere closes it.
import { useRef, useState, type ReactNode } from 'react'
import { Button, DismissableLayer } from '@gpuix/react'
import { Text } from './text'
import { radius, useLook } from './theme'

export type MenuEntry =
  | { id: string; label: string; checked?: boolean; onPress: () => void }
  /** Words that name or explain the choices under them; nothing to press. */
  | { heading: string }
  | 'separator'

export function Menu({ entries, trigger, grow, side = 'bottom', wide }: {
  /** Where the list floats: over a button that sits at the bottom of the window. */
  side?: 'top' | 'bottom'
  /** For choices that explain themselves in a sentence. */
  wide?: boolean
  entries: MenuEntry[]
  /** Takes the room left beside it, and gives all of it to the button. */
  grow?: boolean
  /** The button that opens it: give it `press`. */
  trigger: (press: () => void, open: boolean) => ReactNode
}) {
  const { colors } = useLook()
  const [open, setOpen] = useState(false)
  // A press on the button while open is first a press outside the list: it must not open it again.
  const justClosed = useRef(false)
  const press = () => {
    if (!justClosed.current) setOpen(now => !now)
    justClosed.current = false
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', alignItems: grow ? 'stretch' : 'start', flexGrow: grow ? 1 : 0, minWidth: 0 }}>
      {trigger(press, open)}
      {open && (
        <DismissableLayer onEscapeKeyDown={() => setOpen(false)}>
          <anchored side={side} align="start" gap={4} fit="snap" snapMargin={8} deferred priority={1} occlude>
            <div
              role="menu"
              onMouseDownOutside={() => {
                justClosed.current = true
                setTimeout(() => (justClosed.current = false), 200)
                setOpen(false)
              }}
              style={{ display: 'flex', flexDirection: 'column', gap: 1, minWidth: 200, maxWidth: wide ? 560 : 360, padding: 4, borderRadius: radius.surface, borderWidth: 1, borderColor: colors.hairlineStrong, backgroundColor: colors.surface1 }}
            >
              {entries.map((entry, at) =>
                entry === 'separator' ? (
                  <div key={at} style={{ height: 1, flexShrink: 0, marginTop: 3, marginBottom: 3, backgroundColor: colors.hairline }} />
                ) : 'heading' in entry ? (
                  <div key={at} style={{ display: 'flex', flexShrink: 0, paddingLeft: 30, paddingRight: 8, paddingTop: 4, paddingBottom: 2 }}>
                    <Text size="xs" tone="subtle">{entry.heading}</Text>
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
                    style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minHeight: 28, paddingLeft: 8, paddingRight: 8, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
                  >
                    <div style={{ display: 'flex', width: 14, flexShrink: 0 }}>{entry.checked && <Text tone="accent">✓</Text>}</div>
                    <Text oneLine>{entry.label}</Text>
                  </Button>
                ),
              )}
            </div>
          </anchored>
        </DismissableLayer>
      )}
    </div>
  )
}
