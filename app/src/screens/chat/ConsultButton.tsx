// The stop button while the agent asks for a second opinion: liquid metal that says who is being asked. The advisor is
// one gold drop; the council is three drops circling, one for each voice. Pressing it stops the run, as Stop does.
import { Button } from '@gpuix/react'
import { Icon } from '../../ui/icon'
import type { Item } from '../../bridge'
import { MetalDrop, useClock } from '../../ui/loader'
import { useLook } from '../../ui/theme'

export type Consulting = 'advisor' | 'council'

/** Who the newest unfinished call is asking, if it asks anyone. */
export function consulting(items: Item[]): Consulting | null {
  for (let at = items.length - 1; at >= 0 && items[at]!.kind !== 'user'; at--) {
    const item = items[at]!
    if (item.kind !== 'tool' || item.value.output !== null) continue
    if (item.value.name === 'council_review') return 'council'
    if (item.value.name === 'consult_advisor') return 'advisor'
  }
  return null
}

const GOLD = 42
const VIOLET = 262

export function ConsultButton({ who, box, onStop }: { who: Consulting; box: number; onStop: () => void }) {
  const { colors, reducedMotion } = useLook()
  const now = useClock(50)
  const t = reducedMotion ? 0 : now / 1000
  const drop = box * 0.32
  return (
    <Button
      testId={`consulting-${who}`}
      aria-label={`Asking the ${who}. Stop`}
      onClick={onStop}
      style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: box, height: box, borderRadius: box / 2, flexShrink: 0, cursor: 'pointer', position: 'relative', backgroundColor: colors.surface2, hover: { backgroundColor: colors.surface1 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      {who === 'advisor' ? (
        <MetalDrop size={box * 0.62} hue={GOLD} />
      ) : (
        [0, 1, 2].map(n => {
          const angle = t * 2.2 + (n * 2 * Math.PI) / 3
          const r = box * 0.2
          return (
            <div key={n} style={{ display: 'flex', position: 'absolute', left: box / 2 - drop / 2 + Math.cos(angle) * r, top: box / 2 - drop / 2 + Math.sin(angle) * r }}>
              <MetalDrop size={drop} hue={VIOLET} />
            </div>
          )
        })
      )}
      <div style={{ display: 'flex', position: 'absolute', left: box / 2 - 5, top: box / 2 - 5 }}>
        <Icon name="stop" color={colors.ink} size={10} />
      </div>
    </Button>
  )
}
