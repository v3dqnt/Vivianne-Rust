// Squash and merge, or auto-merge, with the message shown first. A merge cannot be undone, so this box is also the
// question.
import type { MergeMessage } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { Loaded } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

const takenOut = (message: MergeMessage) =>
  message.removed === 1 ? '1 agent credit line was taken out.' : `${message.removed} agent credit lines were taken out.`

export function MergeBox({ number, box, store }: { number: number; box: NonNullable<ReviewsState['merging']>; store: ReviewsStore }) {
  const what = box.auto ? 'Turn on auto-merge' : 'Squash and merge'
  return (
    <Box testId="merge-box" width={560} title={`${what} for #${number}`} onClose={store.closeMerge}>
      <Loaded read={box.message}>
        {message => (
          <>
            <Field testId="merge-headline" label="Headline" value={box.headline} onChange={store.typeHeadline} />
            <Field testId="merge-body" label="Message" value={box.body} rows={4} onChange={store.typeBody} />
            {message.removed > 0 && <Text size="xs" tone="subtle">{takenOut(message)}</Text>}
            {message.leftAlone && <Text size="xs" tone="subtle">{message.leftAlone}</Text>}
            {box.auto && <Text size="xs" tone="subtle">The message is fixed when auto-merge is turned on: later commits are not in it.</Text>}
          </>
        )}
      </Loaded>
      {box.problem && <Text tone="danger">{box.problem}</Text>}
      <BoxButtons>
        <PressButton testId="merge-cancel" onPress={store.closeMerge}>Cancel</PressButton>
        {box.message && 'value' in box.message && (
          <PressButton testId="merge-go" kind="primary" onPress={() => void store.merge()}>{box.busy ? 'Working…' : what}</PressButton>
        )}
      </BoxButtons>
    </Box>
  )
}
