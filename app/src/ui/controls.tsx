// Controls for settings: on and off, one of a few, a typed value that is kept on purpose, and a question before
// something that cannot be taken back.
import { useState, type ReactNode } from 'react'
import { Button, useGpuixRequired } from '@gpuix/react'
import { PressButton } from './button'
import { Box, BoxButtons } from './dialog'
import { Field } from './field'
import { Icon } from './icon'
import { Text } from './text'
import { radius, useLook } from './theme'
import { TYPE } from './typeset'

export function Switch({ on, onChange, label, testId }: { on: boolean; onChange: (on: boolean) => void; label: string; testId?: string }) {
  const { colors, scale } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={`${label}: ${on ? 'on' : 'off'}`}
      aria-selected={on}
      onClick={() => onChange(!on)}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: on ? 'end' : 'start', flexShrink: 0, width: 36 * scale, height: 20 * scale, paddingLeft: 2, paddingRight: 2, borderRadius: 10 * scale, cursor: 'pointer', backgroundColor: on ? colors.accent : colors.surface3, hover: { backgroundColor: on ? colors.accent : colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      {/* Drawn, not boxed: a box here would take the press meant for the switch. */}
      <Icon name="knob" color={on ? colors.onAccent : colors.ink} size={16 * scale} />
    </Button>
  )
}

/** A tick box: 16px, filled with the accent and a check when on, a one-pixel ring in the subtle ink when off. The
 * press target is 28px, so a finger or a pointer does not have to find the box itself. */
export function Checkbox({ on, onChange, label, testId, text }: { on: boolean; onChange: (on: boolean) => void; label: string; testId?: string; /** Words beside the box, pressed with it. */ text?: string }) {
  const { colors } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={label}
      aria-selected={on}
      onClick={() => onChange(!on)}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'center', flexShrink: 0, gap: 4, minWidth: 28, height: 28, paddingRight: text ? 10 : 0, borderRadius: radius.row, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 16, height: 16, marginLeft: text ? 6 : 0, borderRadius: 4, backgroundColor: on ? colors.accent : 'transparent', borderWidth: on ? 0 : 1.5, borderColor: colors.inkSubtle }}>
        {on && <Icon name="check" color={colors.onAccent} size={12} />}
      </div>
      {text && <Text tone="muted">{text}</Text>}
    </Button>
  )
}

/** One of a few, as tabs: words on the page with no track, the picked one in full ink over a short accent line. */
export function Choice<T extends string>({ options, value, onPick, testId }: {
  options: readonly (T | { id: T; label: string })[]
  value: T
  onPick: (value: T) => void
  /** Each option is `<testId>-<id>`. */
  testId: string
}) {
  const { colors, scale } = useLook()
  const renderer = useGpuixRequired()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', minWidth: 0, gap: 4 }}>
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
            // Left and Right move along the choices; Enter or Space picks, so passing over one loads nothing.
            onKeyDown={event => {
              if (event.key === 'left') renderer.focusPrevious?.()
              if (event.key === 'right') renderer.focusNext?.()
            }}
            style={{
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              flexShrink: 0,
              height: 32 * scale,
              paddingLeft: 10,
              paddingRight: 10,
              borderRadius: radius.control,
              cursor: 'pointer',
              backgroundColor: 'transparent',
              hover: { backgroundColor: colors.surface2 },
              active: { backgroundColor: colors.surface3 },
              focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
            }}
          >
            {/* One weight for both, or picking a tab would widen it and move its neighbours. */}
            <text style={{ color: on ? colors.ink : colors.inkSubtle, fontSize: TYPE.small * scale, lineHeight: 20 * scale, marginTop: 4 * scale, fontWeight: 500, whiteSpace: 'nowrap' }}>{label}</text>
            <div style={{ alignSelf: 'stretch', flexShrink: 0, height: 2, marginTop: 4 * scale, borderRadius: 1, backgroundColor: on ? colors.accentText : 'transparent' }} />
          </Button>
        )
      })}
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
