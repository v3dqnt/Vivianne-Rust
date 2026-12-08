// The large search box of a page's header: a well with a glass and the words, and, when it searches on asking, a
// Search button at its end. One component for every page that has one (Discover, Your work).
import { useState } from 'react'
import { PressButton } from './button'
import { Icon } from './icon'
import { sunk } from './raised'
import { radius, useLook } from './theme'

export function SearchBar({ testId, label, placeholder, initial = '', onChange, onSearch }: {
  /** The box; its button is `<testId>-keep`. */
  testId: string
  label: string
  placeholder: string
  initial?: string
  /** Told every change: for a list filtered as you type. */
  onChange?: (text: string) => void
  /** Asked on Enter or Search: for a search that goes out. Without it there is no button. */
  onSearch?: (text: string) => void
}) {
  const { colors, scale, font, dark } = useLook()
  const [text, setText] = useState(initial)
  const [focused, setFocused] = useState(false)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, flexGrow: 1, minWidth: 0, height: 44 * scale, paddingLeft: 14, paddingRight: onSearch ? 6 : 14, borderRadius: radius.surface, backgroundColor: colors.recess, boxShadow: sunk(dark), outlineWidth: focused ? 1 : 0, outlineColor: `${colors.ink}4d` }}>
      <Icon name="search" size={16 * scale} color={colors.inkSubtle} />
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
          onSubmit={() => onSearch?.(text.trim())}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          theme={{ caret: colors.accentText }}
          style={{ color: colors.ink, fontFamily: font, fontSize: 14.5 * scale, lineHeight: 20 * scale }}
        />
      </div>
      {onSearch && <PressButton testId={`${testId}-keep`} onPress={() => onSearch(text.trim())}>Search</PressButton>}
    </div>
  )
}
