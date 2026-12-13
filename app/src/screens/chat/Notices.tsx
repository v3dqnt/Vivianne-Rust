// What the app says in a thread that is not the conversation: a note, a warning or an error, and asking to be allowed.
import type { NoticeKind } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Panel } from './Panel'
import { LEADING, TYPE } from '../../ui/typeset'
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
  const type = { color: hue, fontSize: TYPE.small * scale, lineHeight: Math.round(TYPE.small * LEADING.small * scale) }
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
  const { colors } = useLook()
  return (
    <Panel icon={answer === null ? 'warning' : answer ? 'ok' : 'failed'} tone={answer === null ? 'warn' : answer ? 'good' : 'plain'} label={answer === null ? 'Needs your approval' : answer ? 'Approved' : 'Denied'} arriving={answer === null}>
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, borderRadius: radius.control, backgroundColor: colors.recess }}>
        <Text mono>{title}</Text>
      </div>
      {answer === null ? (
        <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
          <PressButton testId={`allow-${id}`} kind="primary" onPress={() => store.answer(id, true)}>Allow</PressButton>
          <PressButton
            testId={`allow-auto-${id}`}
            label="Allow, and switch this thread to Auto so it stops asking"
            onPress={() => {
              store.setMode('auto')
              store.answer(id, true)
            }}
          >
            Allow and use Auto
          </PressButton>
          <PressButton testId={`deny-${id}`} onPress={() => store.answer(id, false)}>Deny</PressButton>
        </div>
      ) : (
        <Text tone="muted">{answer ? 'Allowed.' : 'Denied.'}</Text>
      )}
    </Panel>
  )
}
