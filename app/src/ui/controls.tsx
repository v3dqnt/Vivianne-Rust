// Controls for settings: on and off, one of a few, a typed value that is kept on purpose, and a question before
// something that cannot be taken back.
import { useState, type ReactNode } from 'react'
import { PressButton } from './button'
import { Box, BoxButtons } from './dialog'
import { Field } from './field'
import { Text } from './text'

export function Switch({ on, onChange, label, testId }: { on: boolean; onChange: (on: boolean) => void; label: string; testId?: string }) {
  return (
    <PressButton testId={testId} selected={on} label={`${label}: ${on ? 'on' : 'off'}`} onPress={() => onChange(!on)}>
      {on ? 'On' : 'Off'}
    </PressButton>
  )
}

export function Choice<T extends string>({ options, value, onPick, testId }: {
  options: readonly (T | { id: T; label: string })[]
  value: T
  onPick: (value: T) => void
  /** Each option is `<testId>-<id>`. */
  testId: string
}) {
  return (
    <>
      {options.map(option => {
        const { id, label } = typeof option === 'string' ? { id: option, label: option } : option
        return (
          <PressButton key={id} testId={`${testId}-${id}`} kind="quiet" selected={value === id} onPress={() => onPick(id)}>{label}</PressButton>
        )
      })}
    </>
  )
}

/** A box and its button. The text is emptied only when `onKeep` answers true. */
export function Keep({ label, placeholder, action, onKeep, initial = '', testId, width = 260 }: {
  label: string
  placeholder?: string
  action: string
  onKeep: (text: string) => Promise<boolean> | boolean | void
  initial?: string
  testId: string
  width?: number
}) {
  const [text, setText] = useState(initial)
  const keep = async () => {
    if ((await onKeep(text)) === true) setText(initial)
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
      <div style={{ display: 'flex', flexDirection: 'column', width }}>
        <Field testId={testId} label={label} value={text} placeholder={placeholder} onChange={setText} onSubmit={() => void keep()} />
      </div>
      <PressButton testId={`${testId}-keep`} onPress={() => void keep()}>{action}</PressButton>
    </div>
  )
}

export interface Question {
  title: string
  detail: string
  yes: string
  go: () => void
}

/** `ask` shows the question; draw `box` somewhere on the page. */
export function useConfirm(): { ask: (question: Question) => void; box: ReactNode } {
  const [question, setQuestion] = useState<Question | null>(null)
  const box = question && (
    <Box testId="confirm" title={question.title} onClose={() => setQuestion(null)}>
      <Text tone="muted">{question.detail}</Text>
      <BoxButtons>
        <PressButton testId="confirm-no" onPress={() => setQuestion(null)}>Cancel</PressButton>
        <PressButton
          testId="confirm-yes"
          kind="danger"
          onPress={() => {
            setQuestion(null)
            question.go()
          }}
        >
          {question.yes}
        </PressButton>
      </BoxButtons>
    </Box>
  )
  return { ask: setQuestion, box }
}
