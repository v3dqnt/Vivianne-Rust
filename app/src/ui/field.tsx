// A box to type in: one line, or several.
import { useEffect, useRef, useState } from 'react'
import { useGpuixRequired, type PublicInstance } from '@gpuix/react'
import { useTypingMark } from './focus'
import { sunk } from './raised'
import { radius, useLook } from './theme'

export function Field({ label, value, onChange, onSubmit, placeholder, rows, testId, size = 13.5, weight = 400, focus }: {
  /** Filled with a function that puts the caret in this box, for a key like `/`. */
  focus?: { current: (() => void) | null }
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
  const typing = useTypingMark()
  const renderer = useGpuixRequired()
  const input = useRef<PublicInstance>(null)
  useEffect(() => {
    if (!focus) return
    const put = () => void (input.current && renderer.focusElement?.(input.current.id))
    focus.current = put
    return () => {
      if (focus.current === put) focus.current = null
    }
  }, [focus, renderer])
  const shared = {
    ref: input,
    testId,
    'aria-label': label,
    value,
    placeholder,
    onChange: (event: { value?: string | null }) => onChange(event.value ?? ''),
    onSubmit,
    onFocus: () => {
      setFocused(true)
      typing.onFocus()
    },
    onBlur: () => {
      setFocused(false)
      typing.onBlur()
    },
    theme: { caret: colors.accentText },
    style: { color: colors.ink, fontFamily: font, fontSize: size * scale, fontWeight: weight, lineHeight: Math.round(size * 1.45) * scale },
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 10, paddingRight: 10, paddingTop: 6, paddingBottom: 6, borderRadius: radius.control, backgroundColor: colors.recess, boxShadow: sunk(dark), outlineWidth: focused ? 2 : 0, outlineColor: colors.accentText }}>
      {rows ? <textarea {...shared} minRows={rows} maxRows={12} /> : <input {...shared} />}
    </div>
  )
}
