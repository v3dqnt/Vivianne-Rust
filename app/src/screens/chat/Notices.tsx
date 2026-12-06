// What the app says in a thread that is not the conversation: a note, a warning or an error, and asking to be allowed.
import type { NoticeKind } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { paper, raised } from '../../ui/raised'
import { radius, SECONDARY, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'

/** A calm note no longer than this, on one line, is a marker rather than a box. */
const SHORT = 60

const LEAD: Record<NoticeKind, string> = { error: 'Error: ', warning: 'Warning: ', info: '' }

/** A short note is small and centred, so it is never mistaken for what the assistant wrote.
 * A problem or a warning is a card, with a picture and a leading word: severity is not told by colour alone. */
export function Notice({ kind, words, index }: { kind: NoticeKind; words: string; index: number }) {
  const look = useLook()
  const { colors, scale, dark } = look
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
    <div testId={`notice-${index}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'flex-start', gap: 8, width: '100%', paddingLeft: 14, paddingRight: 14, paddingTop: 12, paddingBottom: 12, borderRadius: radius.surface + 2, backgroundColor: paper(look), boxShadow: raised(dark) }}>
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
  const look = useLook()
  const { colors, scale, dark } = look
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10, padding: 14, borderRadius: radius.composer, backgroundColor: paper(look), boxShadow: raised(dark) }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <div style={{ width: 8, height: 8, flexShrink: 0, borderRadius: 4, backgroundColor: answer === null ? colors.warning : colors.inkSubtle }} />
        <text style={{ color: answer === null ? colors.warning : colors.inkMuted, fontFamily: SECONDARY, fontSize: 12 * scale, fontWeight: 600 }}>Needs your approval</text>
      </div>
      <Text mono>{title}</Text>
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
