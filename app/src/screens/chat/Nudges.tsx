// What the agent's own checks told it, as toasts in the corner: so a person can see the profiler, the quality checks,
// the watch and the keeper at work. Not part of the conversation.
import { Appear } from '../../ui/motion'
import { floating } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import type { Nudge, ThreadStore } from './store'

/** The reminder without its brackets: a header line, then the points. */
const words = (text: string) => text.replace(/^\[/, '').replace(/\]$/, '')

export function Nudges({ nudges, store }: { nudges: Nudge[]; store: ThreadStore }) {
  const { colors, dark, scale } = useLook()
  if (nudges.length === 0) return null
  return (
    <div testId="nudges" style={{ display: 'flex', flexDirection: 'column', gap: 8, position: 'absolute', top: 12, right: 12, width: 340 * scale }}>
      {nudges.map(n => (
        <Appear key={n.id} as="box" from={-8}>
          <div testId={`nudge-${n.id}`} role="status" style={{ display: 'flex', flexDirection: 'column', gap: 4, padding: 12, borderRadius: radius.surface, backgroundColor: colors.surface1, boxShadow: floating(dark) }}>
            <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' }}>
              <text style={{ color: colors.accentText, fontSize: TYPE.small * scale, fontWeight: 600 }}>{`Nudge · ${n.from}`}</text>
              <div testId={`nudge-close-${n.id}`} role="button" onClick={() => store.dismissNudge(n.id)} style={{ cursor: 'pointer', paddingLeft: 8, paddingRight: 4 }}>
                <text style={{ color: colors.inkMuted, fontSize: TYPE.small * scale }}>Close</text>
              </div>
            </div>
            <text style={{ color: colors.ink, fontSize: TYPE.small * scale }}>{words(n.text)}</text>
          </div>
        </Appear>
      ))}
    </div>
  )
}
