// The search box of a page: a slim field with a glass and the words, and, when it searches on asking, a search button
// beside it. One component for every page that has one (Explore, Your work).
import { useState } from 'react'
import { IconButton } from './button'
import { Icon } from './icon'
import { radius, useLook } from './theme'

export function SearchBar({ testId, label, placeholder, initial = '', onChange, onSearch, autoFocus, onMove, onEnter }: {
  /** The box; its button is `<testId>-keep`. */
  testId: string
  label: string
  placeholder: string
  initial?: string
  /** Told every change: for a list filtered as you type. */
  onChange?: (text: string) => void
  /** Asked on Enter or Search: for a search that goes out. Without it there is no button. */
  onSearch?: (text: string) => void
  /** Takes the keyboard when it appears. */
  autoFocus?: boolean
  /** Up and down, for a list under the box: -1 or 1. */
  onMove?: (by: number) => void
  /** Enter, for that list. */
  onEnter?: () => void
}) {
  const { colors, scale, font } = useLook()
  const [text, setText] = useState(initial)
  const [focused, setFocused] = useState(false)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexGrow: 1, minWidth: 0 }}>
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexGrow: 1, minWidth: 0, height: 36 * scale, paddingLeft: 12, paddingRight: 12, borderRadius: radius.control, backgroundColor: colors.recess, outlineWidth: focused ? 1 : 0, outlineColor: `${colors.ink}4d` }}>
      <Icon name="search" size={14 * scale} color={focused ? colors.ink : colors.inkSubtle} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <input
          testId={testId}
          aria-label={label}
          value={text}
          placeholder={placeholder}
          onChange={(event: { value?: string | null }) => {
            const next = event.value ?? ''
            setText(next)
            onChange?.(next)
          }}
          onSubmit={() => (onEnter ? onEnter() : onSearch?.(text.trim()))}
          autoFocus={autoFocus}
          onKeyDown={event => {
            if (event.key === 'up') onMove?.(-1)
            if (event.key === 'down') onMove?.(1)
          }}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          theme={{ caret: colors.accentText }}
          style={{ color: colors.ink, fontFamily: font, fontSize: 14 * scale, lineHeight: 20 * scale }}
        />
      </div>
    </div>
      {onSearch && <IconButton testId={`${testId}-keep`} icon="search" label="Search" box={36 * scale} onPress={() => onSearch(text.trim())} />}
    </div>
  )
}
