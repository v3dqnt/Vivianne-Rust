// The version control and hosting tools on this computer, and Linear. Looked at only when asked: it runs programs and
// reads saved sign-ins.
import { useState } from 'react'
import type { SourceControlTool, SourceControlTools } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { useConfirm } from '../../../ui/controls'
import { Standing } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import type { PageProps } from '../backend'
import { Item, Section, TINT } from '../List'

export function Tools({ api }: PageProps) {
  const of = useResource(() => null)
  const confirm = useConfirm()
  const [tools, setTools] = useState<SourceControlTools | null>(null)
  const [account, setAccount] = useState<string | null | undefined>(undefined)
  const row = (tool: SourceControlTool) => (
    <Item key={tool.name} icon={tool.install ? 'warning' : 'ok'} color={tool.install ? TINT.orange : TINT.green} title={`${tool.name} ${tool.version ?? ''}`} detail={`${tool.said} ${tool.about}`} end={
      tool.install && (
        <PressButton testId={`install-${tool.name}`} onPress={() => confirm.ask({ title: `Install ${tool.name}?`, detail: `This runs: ${tool.install!.command}. ${tool.install!.terms}`, yes: 'Install', go: () => void of.run('Installing', () => api.sourceControl.install(tool.name)) })}>Install</PressButton>
      )
    } />
  )
  return (
    <>
      <Standing of={of} />
      <Section title="Tools" note="Version control and hosting on this computer">
        {tools ? [...tools.versionControl, ...tools.hosts].map(row) : (
          <Item icon="search" color={TINT.grey} title="Not looked yet" detail="Runs each tool to see its version" end={
            <PressButton testId="look-tools" onPress={() => void of.run('Looking', async () => setTools(await api.sourceControl.tools()))}>Look for the tools</PressButton>
          } />
        )}
      </Section>
      <Section title="Linear" note="Issues shows Linear once connected">
        {account === undefined ? (
          <Item icon="issues" color={TINT.indigo} title="Linear" detail="Not checked yet" end={
            <PressButton testId="look-linear" onPress={() => void of.run('Looking', async () => setAccount(await api.sourceControl.linearAccount()))}>Check the connection</PressButton>
          } />
        ) : account ? (
          <Item icon="issues" color={TINT.indigo} title={account} detail="Connected" end={
            <PressButton testId="linear-off" kind="quiet" onPress={() => void of.run('Disconnecting', async () => {
              await api.sourceControl.disconnectLinear()
              setAccount(null)
            })}>Disconnect</PressButton>
          } />
        ) : (
          <Item icon="issues" color={TINT.indigo} title="Not connected" detail="A key from Linear's settings" end={
            <Secret testId="linear-key" label="Linear key" action="Connect" onKeep={key => of.run('Connecting', async () => setAccount(await api.sourceControl.connectLinear(key)))} />
          } />
        )}
      </Section>
      {confirm.box}
    </>
  )
}
