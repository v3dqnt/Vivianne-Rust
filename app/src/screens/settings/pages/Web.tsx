// The agent's browser and computer use. Installing downloads a program, so it says what and how large first.
import { useState } from 'react'
import type { FoundRelease } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Line, Read, Section } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import type { PageProps } from '../backend'

interface Program {
  findRelease: () => Promise<FoundRelease>
  install: (version: string) => Promise<string>
  check: () => Promise<string>
}

function Install({ name, calls, of, program, ask }: { name: string; calls: Program; of: Resource<unknown>; program: string | null; ask: ReturnType<typeof useConfirm>['ask'] }) {
  const [release, setRelease] = useState<FoundRelease | null>(null)
  return (
    <Line label="Program" hint={program ?? 'Not installed'}>
      {program && <PressButton testId={`check-${name}`} onPress={() => void of.run('Checking', () => calls.check())}>Check</PressButton>}
      <PressButton testId={`find-${name}`} onPress={() => void of.run('Looking for the newest release', async () => setRelease(await calls.findRelease()))}>Find the newest</PressButton>
      {release && (
        <PressButton testId={`install-${name}`} onPress={() => ask({ title: `Download ${name} ${release.version}?`, detail: `${release.size}. Its checksum is ${release.sha256.slice(0, 16)}…`, yes: 'Download and install', go: () => void of.run('Installing', () => calls.install(release.version)) })}>{`Install ${release.version}`}</PressButton>
      )}
    </Line>
  )
}

export function WebPage({ api }: PageProps) {
  const web = useResource(() => api.agentBrowser.read())
  const computer = useResource(() => api.computerUse.read())
  const confirm = useConfirm()
  return (
    <>
      <Read of={web}>
        {page => (
          <Section title="Agent browser" hint={page.browser ?? undefined}>
            <Line label="Let the agent use a browser">
              <Switch testId="browser-on" label="Browser" on={page.enabled} onChange={on => void web.run('Saving', () => api.agentBrowser.setEnabled(on))} />
            </Line>
            <Line label="Use it without asking each time">
              <Switch testId="browser-auto" label="Without asking" on={page.auto} onChange={on => void web.run('Saving', () => api.agentBrowser.setAuto(on))} />
            </Line>
            <Line label="Show its window">
              <Switch testId="browser-headed" label="Window" on={page.headed} onChange={on => void web.run('Saving', () => api.agentBrowser.setHeaded(on))} />
            </Line>
            <Line label="Allowed sites" hint="Empty allows any.">
              <Keep key={page.allowedDomains} testId="domains" label="Allowed sites" initial={page.allowedDomains} placeholder="example.com, docs.rs" action="Save" onKeep={text => void web.run('Saving', () => api.agentBrowser.setAllowedDomains(text.trim()))} />
            </Line>
            <Install name="the browser" calls={api.agentBrowser} of={web} program={page.program} ask={confirm.ask} />
          </Section>
        )}
      </Read>
      <Read of={computer}>
        {page => (
          <Section title="Computer use">
            <Line label="Let the agent use this computer's screen, mouse and keyboard">
              <Switch testId="computer-on" label="Computer use" on={page.enabled} onChange={on => void computer.run('Saving', () => api.computerUse.setEnabled(on))} />
            </Line>
            <Line label="Use it without asking each time">
              <Switch testId="computer-auto" label="Without asking" on={page.auto} onChange={on => void computer.run('Saving', () => api.computerUse.setAuto(on))} />
            </Line>
            <Install name="computer use" calls={api.computerUse} of={computer} program={page.program} ask={confirm.ask} />
          </Section>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
