// Reliability: how new conversations start, what to do when a model fails, limits, and what they may write.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Choice, Keep, Switch, useConfirm } from '../../../ui/controls'
import { Stepper } from '../../../ui/dropdown'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { FailureRules } from './FailureRules'
import { Group } from '../Group'
import type { Mode, ToolProfile } from '../../../bridge'

const PROFILE_HINT: Record<ToolProfile, string> = {
  lean: 'The shell, a few essentials and a short prompt; the model decides how to work. Best with the strongest models; weaker ones tend to do worse. Takes effect in new conversations.',
  standard: 'The tools most work needs. The rest open by group when the agent asks. Takes effect in new conversations.',
  full: 'Every tool in every request. Takes effect in new conversations.',
}

const START_HINT: Record<Mode, string> = {
  auto: 'It works without asking. Work sent from your phone still asks before anything risky.',
  ask: 'You approve each change and command.',
  plan: 'It only looks, and shows you a plan first.',
}

export function ReliabilityPage({ api }: PageProps) {
  const of = useResource(() => api.settings.reliability())
  const access = useResource(() => api.settings.fileAccess())
  const confirm = useConfirm()
  const [exported, setExported] = useState('')
  return (
    <>
      <Read of={of}>
        {page => (
          <>
            {page.startMode && (
              <Group title="New conversations" hint="How much the agent asks. You can change it in each conversation.">
                <Line label="Start in" hint={START_HINT[page.startMode]}>
                  <Choice testId="start-mode" value={page.startMode} onPick={id => void of.run('Saving', () => api.settings.setStartMode(id))} options={[{ id: 'auto', label: 'Auto' }, { id: 'ask', label: 'Ask' }, { id: 'plan', label: 'Plan' }]} />
                </Line>
              </Group>
            )}
            <FailureRules page={page} api={api} run={(what, work) => of.run(what, work)} />
            <Group title="Watch" hint="Cheap models check the agent's work as it goes and nudge it.">
              <Line label="Watch the agent" hint="Asks the agent to prove what it says is done, to stop repeating a failing step, to put back tests it weakened, and to get back to your request when it drifts. Drift checks use your helper model; the rest uses Jev or Laya when you have them, else simple rules. Takes effect in new conversations.">
                <Switch testId="watch" label="Watch the agent" on={page.watch} onChange={on => void of.run('Saving', () => api.settings.setWatch(on))} />
              </Line>
              <Line label="Keep the watch's judgements" hint="Each one is saved on this machine, keys and tokens masked, as training data for a Vivianne model of its own. Nothing is uploaded.">
                <Switch testId="watch-ledger" label="Keep the watch's judgements" on={page.watchLedger} onChange={on => void of.run('Saving', () => api.settings.setWatchLedger(on))} />
              </Line>
              <Line label="Fit tools and guidance to the request (beta)" hint="Sorts each request (a bug fix, a migration, a presentation, an email, a proof…), hides tools that can't help, and gives the agent the checks that fit. Add your own guidance as JSON files in ~/.viv/agent/library. Off by default: in early tests it made runs slower without better results. Takes effect in new conversations.">
                <Switch testId="profiler" label="Fit tools and guidance to the request (beta)" on={page.profiler} onChange={on => void of.run('Saving', () => api.settings.setProfiler(on))} />
              </Line>
            </Group>
            <Group title="Old conversations" hint="A conversation untouched for 90 days shrinks to its name, a summary and a context file.">
              <Line label="Shrink old conversations" hint="Up to 5 a day while the app is idle. A summary is written by your current chat model from a masked excerpt, which may go to a different provider than the one the conversation used. The whole conversation is kept compressed for 30 days.">
                <Switch testId="archive-old-threads" label="Shrink old conversations" on={page.archiveOldThreads} onChange={on => void of.run('Saving', () => api.settings.setArchiveOldThreads(on))} />
              </Line>
              {page.archived.length === 0 && <Text tone="muted">Nothing has shrunk yet.</Text>}
              {page.archived.map(row => (
                <Line key={row.id} label={row.title || 'Untitled'} hint={`The whole conversation is kept ${row.daysLeft} more ${row.daysLeft === 1 ? 'day' : 'days'}.`}>
                  <PressButton testId={`restore-${row.id}`} kind="quiet" onPress={() => void of.run('Restoring', () => api.settings.restoreArchivedThread(row.id))}>Restore</PressButton>
                </Line>
              ))}
            </Group>
            <Group title="Tools the agent sees" hint="Fewer tools and rules mean smaller requests. The agent can always open the rest, and approvals stay the same.">
              <Line label="Tool profile" hint={PROFILE_HINT[page.toolProfile]}>
                <Choice testId="tool-profile" value={page.toolProfile} onPick={id => void of.run('Saving', () => api.settings.setToolProfile(id as ToolProfile))} options={[{ id: 'lean', label: 'Lean' }, { id: 'standard', label: 'Standard' }, { id: 'full', label: 'Full' }]} />
              </Line>
            </Group>
            <Group title="Experimental" hint="Off by default.">
              <Line label="Economy tools" hint="Fewer turns and smaller results: edit can run a check, read can take several files or an outline, command output can be shortened. Takes effect on the next run.">
                <Switch testId="economy-tools" label="Economy tools" on={page.economyTools} onChange={on => void of.run('Saving', () => api.settings.setEconomyTools(on))} />
              </Line>
            </Group>
            <Group title="Learning from computer and browser use" hint="The agent learns do's and don'ts from past runs.">
              <Line label="Learn from how the agent uses them" hint="Notes record which tool ran, whether it worked, a kind of failure and a site's host, never typed text or page content. A model you have chosen reads a summary of them, so those names go to its provider. After a failed desktop call a picture of the whole screen is kept on this machine for 14 days; no model sees it and it is never exported.">
                <Switch testId="reflect-on-use" label="Learn from how the agent uses them" on={page.reflectOnUse} onChange={on => void of.run('Saving', () => api.settings.setReflectOnUse(on))} />
              </Line>
            </Group>
            <Group title="Hivemind" hint="Turns your finished sessions into training records.">
              <Line label="Make training records from my sessions" hint="Needs a model you choose. Each session is masked of keys, addresses, numbers and the like, then sent to that model's provider to be tidied. Nothing is uploaded anywhere else; export writes a file.">
                <Switch testId="hivemind" label="Make training records from my sessions" on={page.hivemind} onChange={on => void of.run('Saving', () => api.settings.setHivemind(on))} />
              </Line>
              <Keep testId="hivemind-model" label="Hivemind model" width={320} placeholder={page.hivemindModel || 'provider/model'} action="Set" onKeep={text => of.run('Saving', () => api.settings.setHivemindModel(text.trim()))} />
              <Text size="xs" tone="subtle">The model that writes the records.</Text>
              <Line label={`${page.hivemindRecords} records kept`} hint={`${Math.round(page.hivemindBytes / 1024)} KB compressed on this machine.`}>
                <PressButton testId="hivemind-export" kind="quiet" onPress={() => void of.run('Exporting', async () => { setExported(api.settings.exportHivemind()) })}>Export to a file</PressButton>
              </Line>
              {exported && <Text tone="muted">{exported}</Text>}
            </Group>
            <Group title="Tool tuning" hint="Fixes small wording slips in tool descriptions.">
              <Line label="Tune tools from their mistakes" hint="Takes effect in new conversations.">
                <Switch testId="tool-tuning" label="Tune tools from their mistakes" on={page.toolTuning} onChange={on => void of.run('Saving', () => api.settings.setToolTuning(on))} />
              </Line>
              <Keep testId="tuning-model" label="Tuning model" width={320} placeholder={page.tuningModel || 'provider/model, a strong one'} action="Set" onKeep={text => of.run('Saving', () => api.settings.setToolTuningModel(text.trim()))} />
              <Text size="xs" tone="subtle">The model that makes the fixes.</Text>
              {page.tuned.length === 0 && <Text tone="muted">No tool has been tuned yet.</Text>}
              {page.tuned.map(row => (
                <Line key={row.tool} label={`${row.tool}, version ${row.version}`} hint="Goes back to the original wording.">
                  <PressButton testId={`revert-${row.tool}`} kind="quiet" onPress={() => void of.run('Reverting', () => api.settings.revertTunedTool(row.tool))}>Revert</PressButton>
                </Line>
              ))}
            </Group>
            <Group title="Limits" hint="Higher values use more of your plan and machine.">
              {page.limits.map(limit => (
                <Line key={limit.id} label={limit.label} hint={`Default ${limit.default} ${limit.unit}.`}>
                  <Stepper testId={`limit-${limit.id}`} label={limit.label} value={limit.value} min={limit.min} max={limit.max} step={1} onChange={value => void of.run('Saving', () => api.settings.setLimit(limit.id, Math.round(value)))} />
                </Line>
              ))}
            </Group>
          </>
        )}
      </Read>
      <Read of={access}>
        {files => (
          <Group title="File access" hint="Where new conversations may write.">
            <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
              {files.modes.map(mode => {
                const set = () => void access.run('Saving', () => api.settings.setDefaultSandbox(mode.id))
                const on = files.current === mode.id
                const ask = () => confirm.ask({ title: 'Make Full access the default?', detail: 'New conversations could then write anywhere you can, outside the project too. Only use it when you trust the tasks to come.', yes: 'Enable Full access', go: set })
                return (
                  <PressButton key={mode.id} testId={`sandbox-${mode.id}`} kind={on ? 'primary' : 'quiet'} selected={on} onPress={() => void (on ? null : mode.needsOk ? ask() : set())}>{mode.label}</PressButton>
                )
              })}
            </div>
            <Text tone="muted">{files.modes.find(mode => mode.id === files.current)?.hint ?? ''}</Text>
            {files.overridden && <Text tone="muted">VIV_SANDBOX is set, so it is what new conversations get.</Text>}
          </Group>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
