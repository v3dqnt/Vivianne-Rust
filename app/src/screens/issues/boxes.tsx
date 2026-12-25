// The new issue's box, and the box that says how many issues a move will change before it does.
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import type { IssuesState, IssuesStore } from './store'

export function NewBox({ state, store }: { state: IssuesState; store: IssuesStore }) {
  const { draft, drafting } = state
  if (!drafting) return null
  return (
    <Box testId="new-box" width={560} title="New issue" onClose={store.closeDraft}>
      <Field testId="new-title" label="Title" placeholder="What needs doing?" value={draft.title} onChange={title => store.typeDraft({ title })} />
      <Field testId="new-body" label="Description" placeholder="Details (optional)" value={draft.body} rows={5} onChange={body => store.typeDraft({ body })} />
      <Text size="xs" weight={600} tone="muted">Labels</Text>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        {state.labels.map(name => <PressButton key={name} testId={`new-label-${name}`} kind="quiet" selected={draft.labels.includes(name)} label={`${draft.labels.includes(name) ? 'Take off' : 'Add'} ${name}`} onPress={() => store.toggleDraft('labels', name)}>{draft.labels.includes(name) ? `${name} ✓` : name}</PressButton>)}
        {state.labels.length === 0 && <Text size="xs" tone="subtle">No labels read yet.</Text>}
      </div>
      <Text size="xs" weight={600} tone="muted">Assignees</Text>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        {state.people.map(name => <PressButton key={name} testId={`new-assign-${name}`} kind="quiet" selected={draft.assignees.includes(name)} label={`${draft.assignees.includes(name) ? 'Take off' : 'Assign'} ${name}`} onPress={() => store.toggleDraft('assignees', name)}>{draft.assignees.includes(name) ? `${name} ✓` : name}</PressButton>)}
      </div>
      <Text size="xs" tone="subtle">What you write is kept if you close this box.</Text>
      {drafting.problem && <Text testId="new-problem" tone="danger">{drafting.problem}</Text>}
      <BoxButtons>
        <PressButton testId="new-close" onPress={store.closeDraft}>Close</PressButton>
        <PressButton testId="new-create" kind="primary" onPress={() => void store.createDraft()}>{drafting.busy ? 'Creating…' : 'Create issue'}</PressButton>
      </BoxButtons>
    </Box>
  )
}

const VERB = { close: 'Close', label: 'Add a label to', assign: 'Assign' } as const

export function BulkBox({ state, store, titles }: { state: IssuesState; store: IssuesStore; titles: (number: number) => string }) {
  const { bulk, chosen } = state
  if (!bulk) return null
  const n = chosen.length
  const count = `${n} ${n === 1 ? 'issue' : 'issues'}`
  const options = bulk.kind === 'label' ? state.labels : bulk.kind === 'assign' ? state.people : []
  return (
    <Box testId="bulk-box" width={520} title={`${VERB[bulk.kind]} ${count}?`} onClose={store.cancelBulk}>
      <Text tone="muted">{bulk.kind === 'close' ? 'They are closed on GitHub. You can reopen each one.' : bulk.kind === 'label' ? 'The label is added to each of them; their other labels stay.' : 'The person is added to each of them; their other assignees stay.'}</Text>
      {options.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
          {options.map(name => <PressButton key={name} testId={`bulk-value-${name}`} kind="quiet" selected={bulk.value === name} label={`Choose ${name}`} onPress={() => store.chooseBulk(name)}>{bulk.value === name ? `${name} ✓` : name}</PressButton>)}
        </div>
      )}
      <div testId="bulk-list" style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
        {chosen.slice(0, 8).map(number => <Text key={number} size="xs" tone="subtle" oneLine>{`#${number} ${titles(number)}`}</Text>)}
        {n > 8 && <Text size="xs" tone="subtle">{`and ${n - 8} more`}</Text>}
      </div>
      {bulk.busy && <Text size="xs" tone="subtle">{`Working… ${bulk.done} of ${n}`}</Text>}
      {bulk.problem && <Text testId="bulk-problem" tone="danger">{bulk.problem}</Text>}
      <BoxButtons>
        <PressButton testId="bulk-cancel" onPress={store.cancelBulk}>Cancel</PressButton>
        <PressButton testId="bulk-go" kind={bulk.kind === 'close' ? 'danger' : 'primary'} onPress={() => void store.runBulk()}>{`${VERB[bulk.kind] === 'Close' ? 'Close' : 'Apply to'} ${count}`}</PressButton>
      </BoxButtons>
    </Box>
  )
}
