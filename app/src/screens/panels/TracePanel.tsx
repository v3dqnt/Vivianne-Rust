// A saved conversation, record by record: what was sent, what each tool was given and gave back, and how long.
import { useEffect, useRef, useState } from 'react'
import type { trace, TraceAsk, TracePage } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Field } from '../../ui/field'
import { words } from '../../ui/resource'
import { Scroll } from '../../ui/page'
import { Text } from '../../ui/text'
import { Icon } from '../../ui/icon'
import { useLook } from '../../ui/theme'
import { TraceRecord } from './TraceRecord'

const SHOWN = 400

type Saved = ReturnType<typeof trace>

export function TracePanel({ thread, open }: { thread: string | null; open: typeof trace }) {
  const { colors } = useLook()
  const [ask, setAsk] = useState<TraceAsk>({ folded: [], calls: false, search: '', selected: null })
  const [page, setPage] = useState<TracePage | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const saved = useRef<Saved | null>(null)
  const asked = useRef(ask)
  asked.current = ask
  const [version, setVersion] = useState(0)

  useEffect(() => {
    if (!thread) return
    let live = true
    let busy = false
    const look = async () => {
      if (busy) return
      busy = true
      try {
        saved.current ??= open(thread)
        if ((await saved.current.refresh(false)) && live) setVersion(n => n + 1)
      } catch (error) {
        if (live) setProblem(words(error))
      }
      busy = false
    }
    void look()
    const timer = setInterval(() => void look(), 1500)
    return () => {
      live = false
      clearInterval(timer)
      saved.current = null
    }
  }, [thread, open])

  useEffect(() => {
    try {
      if (saved.current) setPage(saved.current.view(ask))
    } catch (error) {
      setProblem(words(error))
    }
  }, [ask, version])

  if (!thread) return <Scroll padding={10}><Text tone="subtle">Open a thread to see its trace.</Text></Scroll>
  const fold = (turn: number) => setAsk(now => ({ ...now, folded: now.folded.includes(turn) ? now.folded.filter(t => t !== turn) : [...now.folded, turn] }))
  const detail = ask.selected === null ? null : (saved.current?.detail(ask.selected) ?? null)
  if (detail) return <TraceRecord detail={detail} onBack={() => setAsk(now => ({ ...now, selected: null }))} />
  return (
    <Scroll padding={10}>
      <Field testId="trace-search" label="Search the trace" placeholder="Search the trace" value={ask.search} onChange={search => setAsk(now => ({ ...now, search }))} />
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <PressButton testId="trace-calls" kind="quiet" selected={ask.calls} onPress={() => setAsk(now => ({ ...now, calls: !now.calls }))}>Tool calls only</PressButton>
      </div>
      {(problem ?? page?.problem) && <Text tone="danger">{problem ?? page!.problem!}</Text>}
      {page && page.records === 0 && <Text tone="subtle">Nothing recorded yet.</Text>}
      <div style={{ display: 'flex', flexDirection: 'column' }}>
        {page?.rows.slice(-SHOWN).map(row =>
          row.row === 'turn' ? (
            <Row key={`turn-${row.turn}`} testId={`turn-${row.turn}`} label={row.title} onPress={() => fold(row.turn)}>
              <Icon name={row.folded ? 'chevronRight' : 'chevronDown'} color={colors.inkSubtle} size={13} />
              <Text weight={600} oneLine>{`${row.title} (${row.records})`}</Text>
            </Row>
          ) : (
            <Row key={`record-${row.index}`} testId={`record-${row.index}`} label={`${row.name} ${row.summary}`} onPress={() => setAsk(now => ({ ...now, selected: row.index }))}>
              <Text size="xs" tone={row.failed ? 'danger' : 'muted'}>{row.name}</Text>
              <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                <Text size="xs" oneLine>{row.summary}</Text>
              </div>
              <Text size="xs" tone="subtle">{row.outcome}</Text>
            </Row>
          ),
        )}
      </div>
    </Scroll>
  )
}
