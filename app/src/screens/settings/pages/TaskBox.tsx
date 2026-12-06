// The task form. Rust keeps what it was filled with, so a task changed elsewhere is never silently written over.
import { useState } from 'react'
import type { TaskFields, TaskForm } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice } from '../../../ui/controls'
import { Box, BoxButtons } from '../../../ui/dialog'
import { Field } from '../../../ui/field'
import { words } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

export function TaskBox({ api, form, onFields, onForm, onClose, onSaved }: {
  api: PageProps['api']
  form: TaskForm
  onFields: (fields: TaskFields) => void
  onForm: (form: TaskForm) => void
  onClose: () => void
  onSaved: () => void
}) {
  const [choices] = useState(() => api.tasks.choices())
  const [problem, setProblem] = useState<string | null>(null)
  const fields = form.fields
  const set = (change: Partial<TaskFields>) => onFields({ ...fields, ...change })
  const note = (hint: string) => <Text size="xs" tone="subtle">{hint}</Text>
  const text = (key: 'title' | 'prompt' | 'date' | 'time' | 'every' | 'monthDay' | 'cron' | 'zone', label: string, hint: string, rows?: number) => (
    <>
      <Field testId={`task-${key}`} label={label} placeholder={label} rows={rows} value={fields[key]} onChange={value => set({ [key]: value })} />
      {note(hint)}
    </>
  )
  const attempt = (work: () => void) => {
    try {
      work()
    } catch (error) {
      setProblem(words(error))
    }
  }
  const every = fields.repeat === 'minutes' || fields.repeat === 'hours'
  return (
    <Box testId="task-box" width={520} title={form.id ? 'Change the task' : 'New task'} onClose={onClose}>
      {text('title', 'Title', 'Names the task in the list.')}
      {text('prompt', 'What to ask', 'What the agent is asked each run.', 3)}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        <Choice testId="repeat" options={choices.repeats} value={fields.repeat} onPick={repeat => set({ repeat })} />
      </div>
      {note('How often it runs.')}
      {fields.repeat === 'once' && text('date', 'Date, as 2026-01-31', 'The day it runs.')}
      {every && text('every', 'Every how many', 'Minutes or hours between runs.')}
      {fields.repeat === 'weekly' && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
          {DAYS.map((day, at) => {
            const number = at + 1
            const on = fields.weekdays.includes(number)
            return <PressButton key={day} testId={`day-${number}`} kind="quiet" selected={on} onPress={() => set({ weekdays: on ? fields.weekdays.filter(d => d !== number) : [...fields.weekdays, number].sort() })}>{day}</PressButton>
          })}
        </div>
      )}
      {fields.repeat === 'weekly' && note('The days it runs.')}
      {fields.repeat === 'monthly' && text('monthDay', 'Day of the month', 'The day it runs each month.')}
      {fields.repeat === 'custom' && text('cron', 'Cron line', 'A standard cron schedule.')}
      {!every && fields.repeat !== 'custom' && text('time', 'Time, as 09:30', 'When it runs that day.')}
      {text('zone', 'Time zone', 'The zone its times use.')}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
        <Choice testId="destination" options={choices.destinations.filter(d => d.id !== 'current' || fields.destination === 'current')} value={fields.destination} onPick={destination => set({ destination })} />
      </div>
      {note('Which conversation each run goes into.')}
      {problem && <Text testId="task-problem" tone="danger">{problem}</Text>}
      <BoxButtons>
        {form.id && <PressButton testId="task-review" kind="quiet" onPress={() => attempt(() => { onForm(api.tasks.review(form)); setProblem(null) })}>Read it again</PressButton>}
        <PressButton testId="task-cancel" onPress={onClose}>Cancel</PressButton>
        <PressButton testId="task-save" kind="primary" onPress={() => attempt(() => { api.tasks.save(form); onSaved() })}>Save</PressButton>
      </BoxButtons>
    </Box>
  )
}
