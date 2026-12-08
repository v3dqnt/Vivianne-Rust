// A finished plan: a card of its own, named, with its approval under it. Any other reply is left as it is.
import type { ReactNode } from 'react'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { Panel } from './Panel'
import type { ThreadStore } from './store'

export function Planned({ plan, index, store, children }: { plan: boolean; index: number; store: ThreadStore; children: ReactNode }) {
  if (!plan) return children
  return (
    <Panel testId={`plan-${index}`} icon="file" tone="warn" label="Plan, waiting for your approval" arriving>
      {children}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8, paddingTop: 4 }}>
        <PressButton testId="plan-approve" kind="primary" onPress={store.approvePlan}>Approve and carry it out</PressButton>
        <PressButton testId="plan-more" kind="quiet" onPress={store.keepPlanning}>Keep planning</PressButton>
        <Text size="xs" tone="muted">Nothing has been changed yet.</Text>
      </div>
    </Panel>
  )
}
