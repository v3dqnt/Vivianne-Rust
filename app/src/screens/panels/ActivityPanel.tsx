// What a thread has running behind it (jobs, subagents, tasks) and the files its newest run changed.
import { useState } from 'react'
import type { openApp, WorkLine } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Line, Read, Scroll, Section } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'

export type ActivityCalls = Pick<NonNullable<ReturnType<ReturnType<typeof openApp>['thread']>>, 'work' | 'jobOutput' | 'stopJob' | 'stopSubagent'>

function Running({ chat }: { chat: ActivityCalls }) {
  const of = useResource(() => chat.work(), '', 1000)
  const [output, setOutput] = useState<{ id: string; text: string } | null>(null)
  const rows = (title: string, lines: WorkLine[], stop?: (id: string) => unknown, read?: boolean) =>
    lines.length > 0 && (
      <Section title={title}>
        {lines.map(line => (
          <Line key={line.id} label={line.title} hint={line.under}>
            {read && <PressButton testId={`output-${line.id}`} kind="quiet" onPress={() => setOutput({ id: line.id, text: chat.jobOutput(line.id) })}>Output</PressButton>}
            {stop && line.stoppable && <PressButton testId={`stop-${line.id}`} onPress={() => void of.run('Stopping', () => stop(line.id))}>Stop</PressButton>}
          </Line>
        ))}
      </Section>
    )
  return (
    <Read of={of}>
      {work => {
        if (!work) return <Text tone="subtle">Nothing is running.</Text>
        const run = work.lastRun
        return (
          <>
            {work.said && <Text tone="muted">{work.said}</Text>}
            {work.problem && <Text tone="danger">{work.problem}</Text>}
            {rows('Jobs', work.jobs, chat.stopJob, true)}
            {output && (
              <div testId="job-output" role="document" aria-label={output.text.slice(-5000)} style={{ display: 'flex', flexDirection: 'column' }}>
                <Text size="xs" tone="muted">{output.text.slice(-5000) || 'No output yet.'}</Text>
              </div>
            )}
            {rows('Subagents', work.subagents, chat.stopSubagent)}
            {rows('Tasks', work.tasks)}
            {run && (
              <Section title={run.title}>
                {run.files.map(file => <Line key={file.path} label={file.path} hint={file.note ?? undefined}><Text size="xs" tone="muted">{`${file.mark ?? ''} +${file.added ?? 0} −${file.removed ?? 0}`}</Text></Line>)}
                {run.more > 0 && <Text size="xs" tone="subtle">{`and ${run.more} more`}</Text>}
              </Section>
            )}
            {!work.jobs.length && !work.subagents.length && !work.tasks.length && !run && <Text tone="subtle">Nothing is running.</Text>}
          </>
        )
      }}
    </Read>
  )
}

export function ActivityPanel({ chat }: { chat: ActivityCalls | null }) {
  return <Scroll padding={10}>{chat ? <Running chat={chat} /> : <Text tone="subtle">Open a thread to see what it runs.</Text>}</Scroll>
}
