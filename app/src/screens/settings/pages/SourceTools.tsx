// The version control and hosting tools on this computer, and Linear. Looked at only when asked: it runs programs and
// reads saved sign-ins.
import { useState } from 'react'
import type { SourceControlTool, SourceControlTools } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { useConfirm } from '../../../ui/controls'
import { Line, Section, Standing } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'

export function Tools({ api }: PageProps) {
  const of = useResource(() => null)
  const confirm = useConfirm()
  const [tools, setTools] = useState<SourceControlTools | null>(null)
  const [account, setAccount] = useState<string | null | undefined>(undefined)
  const row = (tool: SourceControlTool) => (
    <Line key={tool.name} label={`${tool.name} ${tool.version ?? ''}`} hint={`${tool.said} ${tool.about}`}>
      {tool.install && (
        <PressButton testId={`install-${tool.name}`} onPress={() => confirm.ask({ title: `Install ${tool.name}?`, detail: `This runs: ${tool.install!.command}. ${tool.install!.terms}`, yes: 'Install', go: () => void of.run('Installing', () => api.sourceControl.install(tool.name)) })}>Install</PressButton>
      )}
    </Line>
  )
  return (
    <>
      <Standing of={of} />
      <Section title="Tools">
        <div style={{ display: 'flex', flexDirection: 'row' }}>
          <PressButton testId="look-tools" onPress={() => void of.run('Looking', async () => setTools(await api.sourceControl.tools()))}>Look for the tools</PressButton>
        </div>
        {tools && [...tools.versionControl, ...tools.hosts].map(row)}
      </Section>
      <Section title="Linear">
        {account === undefined ? (
          <div style={{ display: 'flex', flexDirection: 'row' }}>
            <PressButton testId="look-linear" onPress={() => void of.run('Looking', async () => setAccount(await api.sourceControl.linearAccount()))}>Check the connection</PressButton>
          </div>
        ) : account ? (
          <Line label={account}>
            <PressButton testId="linear-off" onPress={() => void of.run('Disconnecting', async () => {
              await api.sourceControl.disconnectLinear()
              setAccount(null)
            })}>Disconnect</PressButton>
          </Line>
        ) : (
          <Line label="Not connected" hint="A key from Linear's settings.">
            <Secret testId="linear-key" label="Linear key" action="Connect" onKeep={key => of.run('Connecting', async () => setAccount(await api.sourceControl.connectLinear(key)))} />
          </Line>
        )}
        {account === null && <Text size="xs" tone="subtle">Issues shows Linear once it is connected.</Text>}
      </Section>
      {confirm.box}
    </>
  )
}
