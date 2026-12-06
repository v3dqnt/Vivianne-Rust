// What `@` and `/` offer, under their headings. The marked one is what Enter takes.
import { Row } from '../../ui/button'
import { Text } from '../../ui/text'
import { sunk } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import type { ThreadState } from './store'

/** As many as fit; the marked one is always among them. */
const SHOWN = 8

export function Offered({ state, onTake }: { state: ThreadState; onTake: (at: number) => void }) {
  const { colors, dark } = useLook()
  const first = Math.max(0, Math.min(state.at - SHOWN + 1, state.offered.length - SHOWN))
  const shown = state.offered.slice(first, first + SHOWN)
  return (
    // A well in the card, over the text.
    <div role="listbox" aria-label="Suggestions" style={{ display: 'flex', flexDirection: 'column', gap: 1, padding: 4, borderRadius: radius.surface, backgroundColor: colors.recess, boxShadow: sunk(dark) }}>
      {shown.map((offer, index) => {
        const at = first + index
        return (
          <div key={`${offer.group}-${offer.label}-${at}`} style={{ display: 'flex', flexDirection: 'column' }}>
            {(index === 0 || shown[index - 1]!.group !== offer.group) && (
              <div style={{ display: 'flex', paddingLeft: 8, paddingTop: 4 }}>
                <Text size="label" tone="subtle" weight={600}>{offer.group}</Text>
              </div>
            )}
            <Row testId={`suggestion-${at}`} label={`${offer.label} ${offer.detail}`} selected={at === state.at} onPress={() => onTake(at)}>
              <Text oneLine>{offer.label}</Text>
              <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                <Text size="xs" tone="subtle" oneLine>{offer.detail}</Text>
              </div>
            </Row>
          </div>
        )
      })}
    </div>
  )
}
