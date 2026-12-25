// The picked issue: its words and comments, what is done to it in place (title, description, labels, assignees,
// priority), the way to start work on it, and the pull requests linked to it. What GitHub and its people wrote is a
// stranger's text, shown as written.
//
// The one filled button is "Start with Vivianne…" (what the page is for); Plan is beside it; the rest of what can be
// done to the issue is behind one "More" button. Its fields are a table, a name and its values on a line.
import type { ReactNode } from 'react'
import type { IssueDetail, Message } from '../../bridge'
import { openAddress } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { safeLink } from '../../ui/links'
import { Menu, type MenuEntry } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import { Scroll } from '../../ui/page'
import { KeepBox } from '../../ui/panes'
import { Clipped, Text } from '../../ui/text'
import { measure, TYPE } from '../../ui/typeset'
import { Comment, StateBadge } from '../reviews/parts'
import { priorityOf, PRIORITIES } from './query'
import type { IssuesState, IssuesStore } from './store'

/** One name on or off, as a button that says which it is in words. */
function Toggle({ id, name, on, onPress }: { id: string; name: string; on: boolean; onPress: () => void }) {
  return <PressButton testId={id} kind="quiet" selected={on} label={`${on ? 'Take off' : 'Add'} ${name}`} onPress={onPress}>{on ? `${name} ✓` : name}</PressButton>
}

/** A field of the issue: its name in a fixed column, its values beside it. */
function Prop({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', flexShrink: 0, gap: 12 }}>
      <div style={{ display: 'flex', flexShrink: 0, width: 88, paddingTop: 5 }}><Text tone="muted">{name}</Text></div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexShrink: 1, minWidth: 0, gap: 4 }}>{children}</div>
    </div>
  )
}

const chips = (children: ReactNode) => <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 4 }}>{children}</div>

export function Picked({ issue, state, store, viewer, onSend, onOpenPull }: {
  issue: IssueDetail
  state: IssuesState
  store: IssuesStore
  viewer: string | null
  onSend: (message: Message) => void
  onOpenPull?: (number: number) => void
}) {
  const { row } = issue
  const mine = row.labels.map(label => label.name)
  const assigned = row.assignees ?? []
  const priority = priorityOf(row)
  const link = safeLink(issue.url)
  const branch = store.branchName()
  const send = (plan: boolean) => void store.startMessage(plan).then(message => message && onSend(message))
  const missing = PRIORITIES.filter(word => priority !== word && !state.labels.some(label => label.toLowerCase() === `priority: ${word}`))
  const more: MenuEntry[] = [
    ...(branch ? [{ id: 'issue-branch', label: 'Make a branch', onPress: store.makeBranch }, { id: 'issue-copy-branch', label: 'Copy branch name', onPress: store.copyBranch }] : []),
    ...(row.open ? [{ id: 'issue-toggle', label: 'Close issue', onPress: store.toggleOpen }] : []),
    ...(!state.editing ? [{ id: 'issue-edit', label: 'Edit title and description', onPress: store.startEdit }] : []),
    ...(link ? [{ id: 'issue-open', label: 'Open on GitHub', onPress: () => openAddress(link) }] : []),
  ]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', maxWidth: measure(TYPE.body) + 120, gap: 16, paddingLeft: 8, paddingRight: 8, paddingTop: 4, paddingBottom: 40 }}>
      {state.editing ? (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <Field testId="edit-title" label="Title" value={state.editing.title} onChange={store.typeTitle} />
          <Field testId="edit-body" label="Description" value={state.editing.body} rows={6} onChange={store.typeBody} />
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            <PressButton testId="edit-save" onPress={store.saveEdit}>Save</PressButton>
            <PressButton testId="edit-cancel" kind="quiet" onPress={store.cancelEdit}>Cancel</PressButton>
          </div>
        </div>
      ) : (
        <Text size="lg" weight={600}>{`${row.title} #${row.number}`}</Text>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
        <StateBadge state={row.open ? 'open' : 'closed'} />
        <Text size="xs" tone="subtle">{[row.author, issue.opened, mine.join(', '), assigned.length ? `assigned to ${assigned.join(', ')}` : ''].filter(Boolean).join(' · ')}</Text>
      </div>
      <div testId="start-work" style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
        {row.open && <PressButton testId="issue-start" kind="primary" onPress={() => send(false)}>Start with Vivianne…</PressButton>}
        {row.open && <PressButton testId="issue-plan" onPress={() => send(true)}>Plan with Vivianne…</PressButton>}
        {!row.open && <PressButton testId="issue-toggle" onPress={store.toggleOpen}>Reopen issue</PressButton>}
        {more.length > 0 && <Menu align="start" entries={more} trigger={(press, open) => <IconButton testId="issue-more" icon="more" label="More on this issue" selected={open} onPress={press} />} />}
      </div>
      {state.busy && <Text size="xs" tone="subtle">{`${state.busy}…`}</Text>}
      {state.said && <Text testId="issue-said" tone="muted">{state.said}</Text>}
      {state.problem && <Text testId="issue-problem" tone="danger">{state.problem}</Text>}

      <div testId="issue-linked" style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
        <Text size="xs" weight={600} tone="subtle">Linked pull requests</Text>
        {branch && !(issue.linked?.branches ?? []).includes(branch) && <Clipped size="xs" tone="subtle" mono>{`Branch: ${branch}`}</Clipped>}
        {issue.linked === undefined || issue.linked === null ? <Text size="xs" tone="subtle">GitHub could not say what is linked to this issue.</Text>
          : issue.linked.pulls.length === 0 && issue.linked.branches.length === 0 ? <Text size="xs" tone="subtle">No branch or pull request is linked to it yet.</Text>
          : (
            <>
              {issue.linked.pulls.map(pull => (
                <div key={pull.number} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                  {onOpenPull ? <PressButton testId={`linked-pull-${pull.number}`} label={`Open pull request ${pull.number} in Reviews`} onPress={() => onOpenPull(pull.number)}>{`#${pull.number}`}</PressButton> : <Text weight={600}>{`#${pull.number}`}</Text>}
                  <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}><Text size="xs" tone="muted" oneLine>{`${pull.state} · ${pull.title}`}</Text></div>
                </div>
              ))}
              {issue.linked.branches.map(name => <Clipped key={name} size="xs" tone="muted" mono>{`Branch ${name}`}</Clipped>)}
            </>
          )}
      </div>

      <div testId="issue-fields" style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
        <Prop name="Priority">
          {chips(
            <>
              {PRIORITIES.map(word => {
                const name = `priority: ${word}`
                const exists = state.labels.some(label => label.toLowerCase() === name)
                return exists || priority === word ? <Toggle key={word} id={`priority-${word}`} name={word} on={priority === word} onPress={() => store.setPriority(priority === word ? null : word, mine)} /> : null
              })}
              {missing.length > 0 && (
                <Menu
                  entries={missing.map(word => ({ id: `priority-make-${word}`, label: `Make the label “priority: ${word}”`, onPress: () => store.makePriorityLabel(word) }))}
                  trigger={(press, open) => <MenuButton testId="priority-add" label="Add a priority label" tip="A label that is missing is made only when you press it" open={open} press={press} />}
                />
              )}
            </>,
          )}
          <Text size="xs" tone="subtle">Priority is a label like “priority: high”, so it lives in GitHub.</Text>
        </Prop>
        <Prop name="Labels">
          {chips(
            <>
              {state.labels.filter(name => !/^priority\s*[:/-]/i.test(name)).map(name => <Toggle key={name} id={`label-${name}`} name={name} on={mine.includes(name)} onPress={() => store.setFields({ labels: mine.includes(name) ? mine.filter(other => other !== name) : [...mine, name] }, 'Labels changed.')} />)}
              {state.labels.length === 0 && <Text size="xs" tone="subtle">Reading the repository's labels…</Text>}
            </>,
          )}
        </Prop>
        <Prop name="Assignees">
          {chips(
            <>
              {viewer && !assigned.includes(viewer) && <PressButton testId="assign-me" kind="quiet" onPress={() => store.setFields({ assignees: [...assigned, viewer] }, `Assigned to ${viewer}.`)}>Assign to me</PressButton>}
              {state.people.map(name => <Toggle key={name} id={`assign-${name}`} name={name} on={assigned.includes(name)} onPress={() => store.setFields({ assignees: assigned.includes(name) ? assigned.filter(other => other !== name) : [...assigned, name] }, 'Assignees changed.')} />)}
            </>,
          )}
        </Prop>
      </div>

      <Comment who={row.author} when={issue.opened} text={issue.body} />
      {issue.problem && <Text tone="danger">{issue.problem}</Text>}
      {issue.comments.map(said => <Comment key={said.id} who={said.who} when={said.when} text={said.text} />)}
      <KeepBox testId="issue-comment" label="Comment" placeholder="Leave a comment" action="Comment" rows={2} onKeep={text => store.comment(text)} />
    </div>
  )
}

export function Open({ state, store, viewer, onSend, onOpenPull }: { state: IssuesState; store: IssuesStore; viewer: string | null; onSend: (message: Message) => void; onOpenPull?: (number: number) => void }) {
  return (
    <Scroll id={String(state.picked)} padding={8} gap={0}>
      <ReadDetail state={state}>{issue => <Picked issue={issue} state={state} store={store} viewer={viewer} onSend={onSend} onOpenPull={onOpenPull} />}</ReadDetail>
    </Scroll>
  )
}

function ReadDetail({ state, children }: { state: IssuesState; children: (issue: IssueDetail) => ReactNode }) {
  const read = state.detail
  if (!read) return <div style={{ display: 'flex', paddingLeft: 8 }}><Text tone="subtle">Reading…</Text></div>
  if ('problem' in read) return <div style={{ display: 'flex', paddingLeft: 8 }}><Text testId="read-problem" tone="danger">{read.problem}</Text></div>
  return <>{children(read.value)}</>
}
