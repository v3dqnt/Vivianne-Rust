// A box to type in: one line, or several.
import { radius, useLook } from './theme'

export function Field({ label, value, onChange, onSubmit, placeholder, rows, testId }: {
  /** What a screen reader says. */
  label: string
  value: string
  onChange: (value: string) => void
  onSubmit?: () => void
  placeholder?: string
  /** More than one line, growing from this many. */
  rows?: number
  testId?: string
}) {
  const { colors, scale, font } = useLook()
  const shared = {
    testId,
    'aria-label': label,
    value,
    placeholder,
    onChange: (event: { value?: string | null }) => onChange(event.value ?? ''),
    onSubmit,
    theme: { caret: colors.accentText },
    style: { color: colors.ink, fontFamily: font, fontSize: 13 * scale, lineHeight: 20 * scale },
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 10, paddingRight: 10, paddingTop: 7, paddingBottom: 7, borderRadius: radius.control, borderWidth: 1, borderColor: colors.hairline, backgroundColor: colors.recess }}>
      {rows ? <textarea {...shared} minRows={rows} maxRows={12} /> : <input {...shared} />}
    </div>
  )
}
