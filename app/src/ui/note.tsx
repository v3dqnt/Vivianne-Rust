// A note written under a line of a diff, in the box the chat's message box is: its corners, its fill and its send mark.
// What it is for is said in a line above the words, and there is a way to put it away. Changes (a question for Vivianne)
// and Reviews (a comment held for the review) use it.
import { IconButton, PressButton } from './button'
import { useTypingMark } from './focus'
import { lifted, paper } from './raised'
import { Text } from './text'
import { radius, useLook } from './theme'

export function NoteBox({ testId, about, label, placeholder, action, sendId, cancelId, value, onChange, onSend, onCancel }: {
  testId: string
  /** What the note is, and what happens to it. */
  about: string
  /** What a screen reader calls the box. */
  label: string
  placeholder: string
  /** What the send mark does, in words. */
  action: string
  sendId: string
  cancelId: string
  value: string
  onChange: (value: string) => void
  onSend: () => void
  onCancel: () => void
}) {
  const look = useLook()
  const { colors, scale, font, dark } = look
  const typing = useTypingMark()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, paddingLeft: 16, paddingRight: 12, paddingTop: 6, paddingBottom: 6 }}>
      <Text size="xs" tone="muted">{about}</Text>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', gap: 8, paddingLeft: 14, paddingRight: 8, paddingTop: 8, paddingBottom: 8, borderRadius: radius.composer, backgroundColor: dark ? colors.surface1 : paper(look), boxShadow: lifted(dark) }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 3, paddingBottom: 3 }}>
          <textarea
            testId={testId}
            aria-label={label}
            value={value}
            placeholder={placeholder}
            minRows={2}
            maxRows={8}
            onChange={(event: { value?: string | null }) => onChange(event.value ?? '')}
            onFocus={typing.onFocus}
            onBlur={typing.onBlur}
            theme={{ caret: colors.accentText, textMuted: colors.inkSubtle, textFaint: colors.inkSubtle, textDim: colors.inkSubtle }}
            style={{ color: colors.ink, fontFamily: font, fontSize: 14.5 * scale, lineHeight: 22 * scale, width: '100%' }}
          />
        </div>
        <PressButton testId={cancelId} kind="quiet" onPress={onCancel}>Cancel</PressButton>
        <IconButton testId={sendId} icon="arrowUp" label={action} primary box={28 * scale} glyph={16 * scale} onPress={onSend} />
      </div>
    </div>
  )
}
