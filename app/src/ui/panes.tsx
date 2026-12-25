// A page of two columns, a list and what is picked from it, on the window's own surface as the chat is: no card, one
// line between the two, each headed from inside, and a message box to write in.
import { createContext, useContext, useState, type ReactNode } from 'react'
import { IconButton } from './button'
import { useTypingMark } from './focus'
import { useGrid } from './grid'
import { lifted, paper, raised } from './raised'
import { Text } from './text'
import { radius, useLook } from './theme'
import { fill } from './layout'
import { DragArea } from './frame'

/** How high the room is that the window's buttons take at the top of a page. */
export const STRIP = 40

/** Whether a row of tabs stands over the page, and so already leaves that room. */
export const UnderTabs = createContext(false)

export function Panes({ children }: { children: ReactNode }) {
  return <div testId="panes" style={{ display: 'flex', flexDirection: 'row', ...fill }}>{children}</div>
}

/** `list` holds it to the side; without it the pane takes the room left. */
export function Pane({ testId, list, children }: { testId: string; list?: boolean; children: ReactNode }) {
  const { colors } = useLook()
  // One width for every page's list, less of it where the grid has dropped columns.
  const grid = useGrid()
  const under = useContext(UnderTabs)
  const width = list ? (grid.columns === 12 ? 380 : 300) : undefined
  // One that is held to a side has a line on its edge.
  return (
    <div style={{ display: 'flex', flexDirection: 'row', ...(width ? { width, flexShrink: 0, minHeight: 0 } : fill) }}>
      <div testId={testId} style={{ display: 'flex', flexDirection: 'column', ...fill, minWidth: 0 }}>
        {/* The window's buttons lie over this corner, and the rest of the line moves the window. */}
        {!list && !under && <div style={{ display: 'flex', flexDirection: 'row', height: STRIP, flexShrink: 0 }}><DragArea /></div>}
        {children}
      </div>
      {width && <div style={{ width: 1, flexShrink: 0, backgroundColor: colors.hairline }} />}
    </div>
  )
}

/** A pane's heading, as a Settings page's: its name, and a line on what it is for. */
export function PaneHead({ title, about, end }: { title: string; about?: string; end?: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, paddingLeft: 16, paddingRight: 12, paddingTop: 14, paddingBottom: 8 }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
        <Text size="lg" weight={600}>{title}</Text>
        {about && <Text size="xs" tone="subtle">{about}</Text>}
      </div>
      {end}
    </div>
  )
}

/** What a pane says while nothing is picked. */
export function Nothing({ title, hint }: { title: string; hint?: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, alignItems: 'center', justifyContent: 'center', gap: 6, padding: 24 }}>
      <Text size="lg" weight={600}>{title}</Text>
      {hint && <Text tone="subtle">{hint}</Text>}
    </div>
  )
}

/** The chat's message box, for anything else that is written and sent. */
export function WriteBox({ testId, send, label, placeholder, action, value, onChange, onSend, rows }: {
  testId: string
  /** The send button's id. */
  send: string
  label: string
  placeholder: string
  action: string
  value: string
  onChange: (value: string) => void
  onSend: () => void
  /** More than one line, growing from this many. */
  rows?: number
}) {
  const look = useLook()
  const { colors, scale, font, dark } = look
  const typing = useTypingMark()
  const shared = {
    testId,
    'aria-label': label,
    value,
    placeholder,
    onChange: (event: { value?: string | null }) => onChange(event.value ?? ''),
    onSubmit: onSend,
    onFocus: typing.onFocus,
    onBlur: typing.onBlur,
    theme: { caret: colors.accentText, textMuted: colors.inkSubtle, textFaint: colors.inkSubtle, textDim: colors.inkSubtle },
    style: { color: colors.ink, fontFamily: font, fontSize: 14.5 * scale, lineHeight: 22 * scale, width: '100%' },
  } as const
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', flexShrink: 0, gap: 8, paddingLeft: 14, paddingRight: 8, paddingTop: 8, paddingBottom: 8, borderRadius: radius.composer, backgroundColor: look.dark ? colors.surface1 : paper(look), boxShadow: lifted(dark) }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 3, paddingBottom: 3 }}>
        {rows ? <textarea {...shared} minRows={rows} maxRows={10} /> : <input {...shared} />}
      </div>
      <IconButton testId={send} icon="arrowUp" label={action} primary box={28 * scale} glyph={16 * scale} onPress={onSend} />
    </div>
  )
}

/** A write box that holds its own words, and is emptied only when `onKeep` answers true. */
export function KeepBox({ testId, label, placeholder, action, onKeep, rows }: {
  /** The send button is `<testId>-keep`. */
  testId: string
  label: string
  placeholder: string
  action: string
  onKeep: (text: string) => Promise<boolean> | boolean | void
  rows?: number
}) {
  const [text, setText] = useState('')
  const keep = async () => {
    if ((await onKeep(text)) === true) setText('')
  }
  return <WriteBox testId={testId} send={`${testId}-keep`} label={label} placeholder={placeholder} action={action} value={text} onChange={setText} onSend={() => void keep()} rows={rows} />
}
