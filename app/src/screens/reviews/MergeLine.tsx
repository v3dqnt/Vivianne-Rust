// "Can this merge?": one line at the top of a pull request, and the next step as a button. The one primary button of
// the view is here. It is a band across the pane on `surface-1` (what sits on the page), not a card: no corners, and its
// words start where the page's do.
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { CanMerge } from './merge'

export function MergeLine({ said, onNext }: { said: CanMerge; onNext: () => void }) {
  const { colors } = useLook()
  return (
    <div testId="merge-line" style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexShrink: 0, width: '100%', gap: 10, paddingLeft: 16, paddingRight: 12, paddingTop: 10, paddingBottom: 10, backgroundColor: colors.surface1 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Icon name={said.ready ? 'ok' : 'warning'} color={said.ready ? colors.success : colors.inkSubtle} size={16} />
        <Text weight={600}>{said.headline}</Text>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', flexGrow: 1, flexShrink: 1, minWidth: 0, gap: 4 }}>
        <Text testId="merge-parts" size="xs" tone="muted">{[said.checks, said.reviews, said.conflicts, said.findings].join(' · ')}</Text>
      </div>
      {said.next.id !== 'none' && <PressButton testId="next-step" kind="primary" onPress={onNext}>{said.next.label}</PressButton>}
    </div>
  )
}
