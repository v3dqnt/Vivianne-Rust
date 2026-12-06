// A message and what stands under it. The person's sits right in a bubble, the replies it answers set apart inside; a
// reply is markdown; another model's review and the app's own note are cards under a heading. A credential is drawn
// masked until asked for, and is never copied or quoted.
import { shownMessage } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { paper, raised, soft } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import { Cards } from './Cards'
import { Planned } from './Planned'
import { Reply } from './Reply'
import type { ThreadState, ThreadStore } from './store'

export function Said({ text, mine, index, revealed, cards, plan, store }: {
  text: string
  /** The person typed it, or the app did in their place. */
  mine: boolean
  index: number
  revealed: boolean
  cards: ThreadState['cards']
  /** It is the plan waiting for the person's word. */
  plan: boolean
  store: ThreadStore
}) {
  const look = useLook()
  const { colors, dark } = look
  const shown = shownMessage(text, revealed)
  const frame = shown.voice === 'review' ? { edge: colors.accentText, icon: 'eye' as const } : { edge: colors.inkMuted, icon: 'info' as const }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
      {!mine ? (
        // A reply that begins with a blockquote keeps it: only the person's messages are taken apart.
        <Planned plan={plan} index={index} store={store}>
          <Cards source={revealed ? text : shown.copy} index={index} cards={cards} store={store} />
        </Planned>
      ) : shown.heading ? (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 14, borderRadius: radius.composer, backgroundColor: paper(look), boxShadow: raised(dark) }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <Icon name={frame.icon} color={frame.edge} />
            <Text weight={600}>{shown.heading}</Text>
          </div>
          {shown.voice === 'review' ? <Reply source={shown.body} /> : <Text tone="muted">{shown.body}</Text>}
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8, maxWidth: '78%', paddingLeft: 16, paddingRight: 16, paddingTop: 10, paddingBottom: 10, borderRadius: radius.composer + 2, backgroundColor: colors.surface2, boxShadow: soft(dark) }}>
            {shown.quotes.map((quoted, at) => (
              <div key={at} style={{ display: 'flex', flexDirection: 'row', gap: 8, maxHeight: 72, overflow: 'hidden', paddingLeft: 10, paddingRight: 10, paddingTop: 6, paddingBottom: 6, borderRadius: radius.control, backgroundColor: colors.surface3 }}>
                <Icon name="quote" color={colors.accentText} size={13} />
                <Text testId={`quoted-${index}-${at}`} tone="muted">{quoted}</Text>
              </div>
            ))}
            {shown.body !== '' && <Text size="base">{shown.body}</Text>}
          </div>
        </div>
      )}
      {shown.secret && (
        <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
          <PressButton testId={`reveal-${index}`} kind="quiet" onPress={() => store.reveal(index)}>{revealed ? 'Hide secret' : 'Show secret'}</PressButton>
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', justifyContent: mine ? 'end' : 'start', gap: 2 }}>
        <IconButton testId={`copy-${index}`} icon="copy" label="Copy this message" onPress={() => store.copy(shown.copy)} />
        {!mine && <IconButton testId={`quote-${index}`} icon="quote" label="Reply with this quoted" onPress={() => store.quote(shown.copy)} />}
        {mine && <IconButton testId={`rewind-${index}`} icon="rewind" label="Go back to before this message: conversation and files" onPress={() => store.askRewind(index)} />}
      </div>
    </div>
  )
}
