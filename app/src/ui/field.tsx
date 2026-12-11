// A box to type in: one line, or several.
import { useState } from 'react'
import { sunk } from './raised'
import { radius, useLook } from './theme'

export function Field({ label, value, onChange, onSubmit, placeholder, rows, testId, size = 13.5, weight = 400 }: {
  /** What a screen reader says. */
  label: string
  value: string
  onChange: (value: string) => void
  onSubmit?: () => void
  placeholder?: string
  /** More than one line, growing from this many. */
  rows?: number
  testId?: string
  /** The type's size, for a field that stands where a heading will be. */
  size?: number
  weight?: number
}) {
  const { colors, scale, font, dark } = useLook()
  const [focused, setFocused] = useState(false)
  const shared = {
    testId,
    'aria-label': label,
    value,
    placeholder,
    onChange: (event: { value?: string | null }) => onChange(event.value ?? ''),
    onSubmit,
    onFocus: () => setFocused(true),
    onBlur: () => setFocused(false),
    theme: { caret: colors.accentText },
    style: { color: colors.ink, fontFamily: font, fontSize: size * scale, fontWeight: weight, lineHeight: Math.round(size * 1.45) * scale },
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 10, paddingRight: 10, paddingTop: 6, paddingBottom: 6, borderRadius: radius.control, backgroundColor: colors.recess, boxShadow: sunk(dark), outlineWidth: focused ? 1 : 0, outlineColor: `${colors.ink}4d` }}>
      {rows ? <textarea {...shared} minRows={rows} maxRows={12} /> : <input {...shared} />}
    </div>
  )
}
