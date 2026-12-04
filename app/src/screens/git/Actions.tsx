// GitHub's workflow runs, of this repository or a watched one: one run's jobs, a job's log, cancel and run again.
import { useState } from 'react'
import type { RunMove } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Read, Section } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { GitRepository } from './Git'

const MOVES: Record<RunMove, string> = { cancel: 'Cancel', rerunFailed: 'Run failed jobs again', rerun: 'Run again' }

function Run({ repo, target, id }: { repo: GitRepository; target: string | null; id: number }) {
  const { colors } = useLook()
  const of = useResource(() => repo.run(target, id), `${target}-${id}`)
  const [log, setLog] = useState<string | null>(null)
  return (
    <Section>
      <Read of={of}>
        {detail => (
          <>
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
              {detail.run.moves.map(move => (
                <PressButton key={move} testId={`run-${move}`} onPress={() => void of.run(MOVES[move], () => repo.changeRun(target, id, move))}>{MOVES[move]}</PressButton>
              ))}
            </div>
            {detail.problem && <Text tone="danger">{detail.problem}</Text>}
            {detail.jobs.map(job => (
              <div key={job.id} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                  <Text weight={600}>{job.stage.name}</Text>
                  <Text size="xs" tone={job.stage.conclusion === 'failure' ? 'danger' : 'subtle'}>{`${job.stage.conclusion || job.stage.status} ${job.stage.took}`}</Text>
                  <PressButton testId={`log-${job.id}`} kind="quiet" onPress={() => void of.run('Reading the log', async () => setLog((await repo.jobLog(target, job.id)).text))}>Log</PressButton>
                </div>
                {job.steps.map((step, at) => <Text key={at} size="xs" tone={step.conclusion === 'failure' ? 'danger' : 'muted'}>{`${step.name} · ${step.conclusion || step.status} ${step.took}`}</Text>)}
              </div>
            ))}
            {log !== null && (
              <div role="document" aria-label={log.slice(-4000)} style={{ display: 'flex', flexDirection: 'column', padding: 8, borderRadius: radius.control, backgroundColor: colors.recess }}>
                <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 }}>{log.slice(-6000) || 'The log is empty.'}</text>
              </div>
            )}
          </>
        )}
      </Read>
    </Section>
  )
}

export function Actions({ repo }: { repo: GitRepository }) {
  const [target, setTarget] = useState<string | null>(null)
  const [picked, setPicked] = useState<number | null>(null)
  const watched = useResource(() => repo.watched())
  const runs = useResource(() => repo.runs(target), String(target))
  const choose = (next: string | null) => {
    setTarget(next)
    setPicked(null)
  }
  return (
    <>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 4 }}>
        <PressButton testId="repo-here" kind="quiet" selected={target === null} onPress={() => choose(null)}>This repository</PressButton>
        {watched.data?.map(name => <PressButton key={name} testId={`repo-${name}`} kind="quiet" selected={target === name} onPress={() => choose(name)}>{name}</PressButton>)}
        {target && <PressButton testId="unwatch" kind="quiet" onPress={() => void watched.run('Removing', () => repo.unwatch(target)).then(() => choose(null))}>Stop watching</PressButton>}
        <PressButton testId="runs-refresh" kind="quiet" onPress={() => void runs.reload()}>Refresh</PressButton>
      </div>
      <Keep testId="watch" label="Watch a repository" placeholder="owner/repo" action="Watch" onKeep={typed => watched.run('Adding', () => void repo.watch(typed))} />
      {watched.problem && <Text tone="danger">{watched.problem}</Text>}
      <Read of={runs}>
        {found => (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
            {found.rows.length === 0 && <Text tone="subtle">No workflow has run.</Text>}
            {found.rows.map(run => (
              <div key={run.id} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <Row testId={`workflow-${run.id}`} label={`${run.title}, ${run.stage.conclusion || run.stage.status}`} selected={picked === run.id} onPress={() => setPicked(picked === run.id ? null : run.id)}>
                  <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 4, paddingBottom: 4 }}>
                    <Text weight={500} oneLine>{run.title}</Text>
                    <Text size="xs" tone="subtle" oneLine>{`${run.workflow} #${run.number} · ${run.branch} · ${run.event} · ${run.started}`}</Text>
                  </div>
                  <Text size="xs" tone={run.stage.conclusion === 'failure' ? 'danger' : 'muted'}>{run.stage.conclusion || run.stage.status}</Text>
                </Row>
                {picked === run.id && <Run repo={repo} target={target} id={run.id} />}
              </div>
            ))}
          </div>
        )}
      </Read>
    </>
  )
}
