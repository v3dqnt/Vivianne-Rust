// What the app says in a thread that is not the conversation: a note, a warning or an error, and asking to be allowed.
import type { NoticeKind } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, SECONDARY, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'

/** A calm note no longer than this, on one line, is a marker rather than a box. */
const SHORT = 60

const LEAD: Record<NoticeKind, string> = { error: 'Error: ', warning: 'Warning: ', info: '' }

/** A short note is small and centred, so it is never mistaken for what the assistant wrote.
 * A problem or a warning is a card, with a picture and a leading word: severity is not told by colour alone. */
export function Notice({ kind, words, index }: { kind: NoticeKind; words: string; index: number }) {
  const { colors, scale } = useLook()
  const hue = kind === 'error' ? colors.danger : kind === 'warning' ? colors.warning : colors.inkMuted
  const said = LEAD[kind] + words
  const type = { color: hue, fontSize: 13 * scale }
  if (kind === 'info' && [...said].length <= SHORT && !said.includes('\n')) {
    return (
      <div testId={`marker-${index}`} style={{ display: 'flex', flexDirection: 'row', justifyContent: 'center', width: '100%' }}>
        <text style={type}>{said}</text>
      </div>
    )
  }
  return (
    <div testId={`notice-${index}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'flex-start', width: '100%', gap: 10, paddingLeft: 14, paddingRight: 14, paddingTop: 11, paddingBottom: 11, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      {kind !== 'info' && (
        <div testId={`notice-icon-${index}`} style={{ display: 'flex', flexShrink: 0, paddingTop: 2 }}>
          <Icon name={kind === 'error' ? 'failed' : 'warning'} color={hue} size={14} />
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <text style={type}>{said}</text>
      </div>
    </div>
  )
}

export function Approval({ id, title, answer, store }: { id: string; title: string; answer: boolean | null; store: ThreadStore }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10, padding: 16, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Icon name={answer === null ? 'warning' : answer ? 'ok' : 'failed'} color={answer === null ? colors.warning : colors.inkSubtle} size={14} />
        <text style={{ color: answer === null ? colors.warning : colors.inkMuted, fontFamily: SECONDARY, fontSize: 12 * scale, fontWeight: 600 }}>Needs your approval</text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, paddingLeft: 10, paddingRight: 10, paddingTop: 8, paddingBottom: 8, borderRadius: radius.control, backgroundColor: colors.recess }}>
        <Text mono>{title}</Text>
      </div>
      {answer === null ? (
        <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
          <PressButton testId={`allow-${id}`} kind="primary" onPress={() => store.answer(id, true)}>Allow</PressButton>
          <PressButton testId={`deny-${id}`} onPress={() => store.answer(id, false)}>Deny</PressButton>
        </div>
      ) : (
        <Text tone="muted">{answer ? 'Allowed.' : 'Denied.'}</Text>
      )}
    </div>
  )
}
