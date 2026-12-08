// The agent asks the person questions: each with its options, a picture where it has one, and room for their own words.
import { useState } from 'react'
import type { AskAnswer, AskAnswerItem, AskDiagram, AskQuestion } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Panel } from './Panel'
import { LEADING, TYPE } from '../../ui/typeset'
import type { ThreadStore } from './store'

/** The picture as boxes in a row or a column, then each arrow as a line of words. It is words as well as boxes, so a screen reader and the
 * terminal read the same thing. */
export function Picture({ diagram, testId }: { diagram: AskDiagram; testId?: string }) {
  const { colors } = useLook()
  const name = (id: string) => diagram.nodes.find(n => n.id === id)?.label ?? id
  const across = diagram.layout !== 'top_to_bottom'
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10, borderRadius: radius.control, backgroundColor: colors.recess }}>
      <div style={{ display: 'flex', flexDirection: across ? 'row' : 'column', flexWrap: 'wrap', gap: 6 }}>
        {diagram.nodes.map(node => (
          <div key={node.id} style={{ display: 'flex', paddingLeft: 10, paddingRight: 10, paddingTop: 4, paddingBottom: 4, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
            <Text size="xs" mono={node.kind === 'store' || node.kind === 'service'}>{node.label}</Text>
          </div>
        ))}
      </div>
      {(diagram.edges ?? []).map((edge, n) => (
        <Text key={n} size="xs" tone="muted">{`${name(edge.from)} ${edge.style === 'dashed' ? '-->' : '->'} ${name(edge.to)}${edge.label ? ` (${edge.label})` : ''}`}</Text>
      ))}
    </div>
  )
}

function Option({ label, description, diagram, picked, many, onPress, testId }: {
  label: string
  description?: string
  diagram?: AskDiagram
  picked: boolean
  many: boolean
  onPress: () => void
  testId: string
}) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      <PressButton testId={testId} kind={picked ? 'primary' : 'secondary'} selected={picked} label={`${label}${many ? (picked ? ', chosen' : '') : ''}`} onPress={onPress}>
        {label}
      </PressButton>
      {description && <text style={{ color: colors.inkMuted, fontSize: TYPE.small * scale, lineHeight: Math.round(TYPE.small * LEADING.small * scale) }}>{description}</text>}
      {diagram && <Picture diagram={diagram} />}
    </div>
  )
}

function said(item: AskAnswerItem | undefined): string {
  if (!item || (item.selected.length === 0 && item.custom === undefined)) return 'Skipped.'
  return [...item.selected, ...(item.custom === undefined ? [] : [item.custom])].join(', ')
}

export function Asking({ id, questions, answer, store }: { id: string; questions: AskQuestion[]; answer: AskAnswer | null; store: ThreadStore }) {
  const [picks, setPicks] = useState<Record<string, string[]>>({})
  const [typed, setTyped] = useState<Record<string, string>>({})
  const [refused, setRefused] = useState<string | null>(null)
  const open = answer === null

  const pick = (q: AskQuestion, label: string) =>
    setPicks(now => {
      const had = now[q.id] ?? []
      const next = q.multiSelect ? (had.includes(label) ? had.filter(l => l !== label) : [...had, label]) : had.includes(label) ? [] : [label]
      return { ...now, [q.id]: next }
    })

  const send = () => {
    const items: AskAnswerItem[] = questions.map(q => {
      const words = (typed[q.id] ?? '').trim()
      const selected = picks[q.id] ?? []
      // Their own words replace a single choice; with several allowed, both are kept.
      return words === '' ? { id: q.id, selected } : q.multiSelect ? { id: q.id, selected, custom: words } : { id: q.id, selected: [], custom: words }
    })
    setRefused(store.answerQuestions(id, { answers: items }))
  }

  return (
    <Panel testId={`asking-${id}`} icon={open ? 'warning' : 'ok'} tone={open ? 'warn' : 'good'} label={open ? 'Needs your answer' : 'Answered'} arriving={open}>
      {questions.map(q => (
        <div key={q.id} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          {q.header && <Text size="label" tone="muted" weight={600}>{q.header}</Text>}
          <Text weight={600}>{q.question}</Text>
          {q.detail && <Text tone="muted">{q.detail}</Text>}
          {q.diagram && <Picture diagram={q.diagram} testId={`picture-${q.id}`} />}
          {open ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              {(q.options ?? []).map(o => (
                <Option key={o.label} testId={`option-${q.id}-${o.label}`} label={o.label} description={o.description} diagram={o.diagram} many={q.multiSelect === true} picked={(picks[q.id] ?? []).includes(o.label)} onPress={() => pick(q, o.label)} />
              ))}
              <Field testId={`words-${q.id}`} label={q.options ? 'Or in your own words' : 'Your answer'} value={typed[q.id] ?? ''} onChange={v => setTyped(now => ({ ...now, [q.id]: v }))} placeholder="Leave empty to skip" />
            </div>
          ) : (
            <Text tone="muted" testId={`answer-${q.id}`}>{said(answer.answers.find(a => a.id === q.id))}</Text>
          )}
        </div>
      ))}
      {open && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          {refused && <Text tone="danger">{refused}</Text>}
          <div style={{ display: 'flex', flexDirection: 'row' }}>
            <PressButton testId={`send-answers-${id}`} kind="primary" onPress={send}>Send answers</PressButton>
          </div>
        </div>
      )}
    </Panel>
  )
}
