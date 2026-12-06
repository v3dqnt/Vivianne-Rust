// A finished plan: a card of its own, named, with its approval under it. Any other reply is left as it is.
import type { ReactNode } from 'react'
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { paper, raised } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'

export function Planned({ plan, index, store, children }: { plan: boolean; index: number; store: ThreadStore; children: ReactNode }) {
  const look = useLook()
  const { colors, dark } = look
  if (!plan) return children
  return (
    <div testId={`plan-${index}`} style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 14, borderRadius: radius.composer, backgroundColor: paper(look), boxShadow: raised(dark) }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Icon name="file" color={colors.warning} />
        <Text weight={600}>Plan, waiting for your approval</Text>
      </div>
      {children}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8, paddingTop: 4 }}>
        <PressButton testId="plan-approve" kind="primary" onPress={store.approvePlan}>Approve and carry it out</PressButton>
        <PressButton testId="plan-more" kind="quiet" onPress={store.keepPlanning}>Keep planning</PressButton>
        <Text size="xs" tone="subtle">Nothing has been changed yet.</Text>
      </div>
    </div>
  )
}
