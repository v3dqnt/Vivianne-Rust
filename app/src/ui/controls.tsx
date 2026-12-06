// Controls for settings: on and off, one of a few, a typed value that is kept on purpose, and a question before
// something that cannot be taken back.
import { useState, type ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { PressButton } from './button'
import { Box, BoxButtons } from './dialog'
import { Field } from './field'
import { Icon } from './icon'
import { sunk } from './raised'
import { Text } from './text'
import { radius, useLook } from './theme'

export function Switch({ on, onChange, label, testId }: { on: boolean; onChange: (on: boolean) => void; label: string; testId?: string }) {
  const { colors, scale } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={`${label}: ${on ? 'on' : 'off'}`}
      aria-selected={on}
      onClick={() => onChange(!on)}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: on ? 'end' : 'start', flexShrink: 0, width: 36 * scale, height: 20 * scale, paddingLeft: 2, paddingRight: 2, borderRadius: 10 * scale, cursor: 'pointer', backgroundColor: on ? colors.primary : colors.surface3, hover: { backgroundColor: on ? colors.primaryHover : colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      {/* Drawn, not boxed: a box here would take the press meant for the switch. */}
      <Icon name="knob" color={on ? colors.onPrimary : colors.ink} size={16 * scale} />
    </Button>
  )
}

/** One of a few, as a segmented control: the options sit in one sunken track, and the picked one is raised out of it. */
export function Choice<T extends string>({ options, value, onPick, testId }: {
  options: readonly (T | { id: T; label: string })[]
  value: T
  onPick: (value: T) => void
  /** Each option is `<testId>-<id>`. */
  testId: string
}) {
  const { colors, scale, dark } = useLook()
  // The outer row keeps the track as wide as its options, whether it sits in a column or beside a label.
  return (
    <div style={{ display: 'flex', flexDirection: 'row', minWidth: 0 }}>
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', minWidth: 0, gap: 2, padding: 2, borderRadius: radius.control, backgroundColor: colors.recess, boxShadow: sunk(dark) }}>
      {options.map(option => {
        const { id, label } = typeof option === 'string' ? { id: option, label: option } : option
        const on = value === id
        return (
          <Button
            key={id}
            testId={`${testId}-${id}`}
            aria-label={label}
            aria-selected={on}
            onClick={() => onPick(id)}
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              height: 24 * scale,
              paddingLeft: 10,
              paddingRight: 10,
              borderRadius: radius.tab,
              cursor: 'pointer',
              backgroundColor: on ? colors.surface3 : 'transparent',
              boxShadow: on ? { offsetX: 0, offsetY: 1, blurRadius: 3, spreadRadius: 0, color: '#00000059' } : [],
              hover: on ? {} : { backgroundColor: colors.surface2 },
              focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
            }}
          >
            <text style={{ color: on ? colors.ink : colors.inkMuted, fontSize: 13 * scale, fontWeight: on ? 500 : 400, whiteSpace: 'nowrap' }}>{label}</text>
          </Button>
        )
      })}
    </div>
    </div>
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
