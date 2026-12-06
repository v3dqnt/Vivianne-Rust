// What is recorded on this computer, whether any of it is shared, and sending a report.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Actions, Group, Labeled } from '../Group'

export function DiagnosticsPage({ api }: PageProps) {
  const sharing = useResource(() => api.diagnostics.sharing())
  const recorded = useResource(() => api.diagnostics.recorded())
  const confirm = useConfirm()
  const [text, setText] = useState('')
  const [attach, setAttach] = useState(false)
  const send = () =>
    confirm.ask({
      title: 'Send this report?',
      detail: attach ? 'Your words and the recorded events are sent to the report address.' : 'Your words are sent to the report address.',
      yes: 'Send',
      go: () => void sharing.run('Sending', async () => {
        const answer = await api.diagnostics.send(text.trim(), attach)
        setText('')
        return answer
      }),
    })
  return (
    <>
      <Read of={sharing}>
        {page => (
          <Group title="Sharing" hint="Decide what is shared.">
            <Line label="Share usage and crash reports" hint="Sends usage counts and crash reports.">
              <Switch testId="share" label="Share" on={page.share} onChange={on => void sharing.run('Saving', () => api.diagnostics.setSharing(on))} />
            </Line>
            <Line label="Report address" hint="Where reports are sent.">
              <Keep key={page.endpoint} testId="endpoint" width={320} label="Report address" initial={page.endpoint} placeholder="https://" action="Save" onKeep={address => void sharing.run('Saving', () => api.diagnostics.setAddress(address.trim()))} />
            </Line>
          </Group>
        )}
      </Read>
      <Read of={recorded}>
        {page => (
          <Group title="Recorded on this computer" hint={`${page.events} events since ${page.since}`}>
            {page.kinds.map(kind => <Line key={kind.name} label={kind.name}><Text tone="muted">{String(kind.count)}</Text></Line>)}
            {page.crashes.map((crash, at) => <Text key={at} size="xs" tone="muted">{`${crash.time} ${crash.message}`}</Text>)}
            <Actions>
              <PressButton testId="clear-recorded" kind="quiet" onPress={() => confirm.ask({ title: 'Clear what is recorded?', detail: 'Recorded events and crashes are deleted.', yes: 'Clear', go: () => void recorded.run('Clearing', () => api.diagnostics.clear()) })}>Clear</PressButton>
            </Actions>
          </Group>
        )}
      </Read>
      <Group wide title="Send a report" hint="Tell us what went wrong.">
        <Labeled label="What happened" hint="Describe the problem in your own words.">
          <Field testId="report" label="What happened" placeholder="What you did, what you expected, what you saw" rows={3} value={text} onChange={setText} />
        </Labeled>
        <Line label="Attach the recorded events" hint="Adds the events recorded here.">
          <Switch testId="attach" label="Attach" on={attach} onChange={setAttach} />
        </Line>
        <Actions>
          <PressButton testId="send-report" kind="primary" onPress={() => text.trim() && send()}>Send</PressButton>
        </Actions>
      </Group>
      {confirm.box}
    </>
  )
}
