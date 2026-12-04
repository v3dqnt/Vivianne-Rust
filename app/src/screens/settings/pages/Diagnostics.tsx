// What is recorded on this computer, whether any of it is shared, and sending a report.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read, Section } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'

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
          <Section title="Sharing">
            <Line label="Share usage and crash reports">
              <Switch testId="share" label="Share" on={page.share} onChange={on => void sharing.run('Saving', () => api.diagnostics.setSharing(on))} />
            </Line>
            <Line label="Report address">
              <Keep key={page.endpoint} testId="endpoint" width={320} label="Report address" initial={page.endpoint} placeholder="https://" action="Save" onKeep={address => void sharing.run('Saving', () => api.diagnostics.setAddress(address.trim()))} />
            </Line>
          </Section>
        )}
      </Read>
      <Read of={recorded}>
        {page => (
          <Section title="Recorded on this computer" hint={`${page.events} events since ${page.since}`}>
            {page.kinds.map(kind => <Line key={kind.name} label={kind.name}><Text tone="muted">{String(kind.count)}</Text></Line>)}
            {page.crashes.map((crash, at) => <Text key={at} size="xs" tone="muted">{`${crash.time} ${crash.message}`}</Text>)}
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="clear-recorded" kind="quiet" onPress={() => confirm.ask({ title: 'Clear what is recorded?', detail: 'The recorded events and crashes are deleted.', yes: 'Clear', go: () => void recorded.run('Clearing', () => api.diagnostics.clear()) })}>Clear</PressButton>
            </div>
          </Section>
        )}
      </Read>
      <Section title="Send a report">
        <Field testId="report" label="What happened" placeholder="What happened" rows={3} value={text} onChange={setText} />
        <Line label="Attach the recorded events">
          <Switch testId="attach" label="Attach" on={attach} onChange={setAttach} />
        </Line>
        <div style={{ display: 'flex', flexDirection: 'row' }}>
          <PressButton testId="send-report" onPress={() => text.trim() && send()}>Send</PressButton>
        </div>
      </Section>
      {confirm.box}
    </>
  )
}
