// Scheduled tasks: the list, and the form one is written and changed with.
import { useState } from 'react'
import type { TaskFields, TaskForm, TaskState } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read } from '../../../ui/page'
import { useResource, words } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { TaskBox } from './TaskBox'
import { Actions, Empty, Group } from '../Group'

export function Tasks({ api }: PageProps) {
  const [state, setState] = useState<TaskState | 'all'>('all')
  const [query, setQuery] = useState('')
  const of = useResource(() => api.tasks.list(state === 'all' ? undefined : state, query), `${state} ${query}`, 5000)
  const confirm = useConfirm()
  const [form, setForm] = useState<TaskForm | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const open = (id?: string) => {
    try {
      setForm(api.tasks.open(id))
      setProblem(null)
    } catch (error) {
      setProblem(words(error))
    }
  }
  return (
    <>
      {/* One toolbar over the list: find, narrow, add. */}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexShrink: 0 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Field testId="task-search" label="Search tasks" placeholder="Search tasks" value={query} onChange={setQuery} />
        </div>
        <Choice testId="tasks" value={state} onPick={setState} options={[{ id: 'all', label: 'All' }, { id: 'enabled', label: 'On' }, { id: 'paused', label: 'Paused' }, { id: 'ended', label: 'Ended' }] as const} />
        <PressButton testId="task-new" kind="primary" onPress={() => open()}>New task</PressButton>
      </div>
      {problem && <Text tone="danger">{problem}</Text>}
      <Read of={of}>
        {list => (
          <Group title="Scheduled tasks" hint="Prompts the agent runs on a schedule.">
            {list.rows.length === 0 && <Empty>{query.trim() || state !== 'all' ? 'None to show.' : 'None yet. Press New task, or ask the agent for one.'}</Empty>}
            {list.rows.map(row => (
              <Line key={row.id} label={row.title} hint={row.state === 'ended' ? 'Ended' : `${row.state === 'paused' ? 'Paused' : 'Next'} ${new Date(row.nextAt).toLocaleString()}${row.queued ? ', queued' : ''}`}>
                <PressButton testId={`edit-${row.id}`} onPress={() => open(row.id)}>Edit</PressButton>
                {row.state !== 'ended' && (
                  <PressButton testId={`pause-${row.id}`} onPress={() => void of.run('Saving', () => api.tasks.setActive(row.id, row.state === 'paused', row.updatedAt))}>{row.state === 'paused' ? 'Resume' : 'Pause'}</PressButton>
                )}
                <PressButton testId={`run-${row.id}`} onPress={() => void of.run('Queueing', () => api.tasks.runNow(row.id))}>Run now</PressButton>
                <PressButton testId={`delete-${row.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Delete ${row.title}?`, detail: 'The task and its records are deleted.', yes: 'Delete', go: () => void of.run('Deleting', () => api.tasks.delete(row.id)) })}>Delete</PressButton>
              </Line>
            ))}
            {list.hasEnded && (
              <Actions>
                <PressButton testId="clear-ended" kind="quiet" onPress={() => confirm.ask({ title: 'Clear ended tasks?', detail: 'Ended tasks and their records are deleted.', yes: 'Clear', go: () => void of.run('Clearing', () => `Cleared ${api.tasks.clearEnded()}.`) })}>Clear ended tasks</PressButton>
              </Actions>
            )}
          </Group>
        )}
      </Read>
      {form && (
        <TaskBox
          api={api}
          form={form}
          onFields={(fields: TaskFields) => setForm({ ...form, fields })}
          onForm={setForm}
          onClose={() => setForm(null)}
          onSaved={() => {
            setForm(null)
            void of.reload()
          }}
        />
      )}
      {confirm.box}
    </>
  )
}
