// The agent's browser. Installing downloads a program, so it says what and how large first.
import { useState } from 'react'
import type { FoundRelease } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice, Keep, Switch, useConfirm } from '../../../ui/controls'
import { Read } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Item, Lists, Pad, Section, TINT } from '../List'

export interface Program {
  findRelease: () => Promise<FoundRelease>
  install: (version: string) => Promise<string>
  check: () => Promise<string>
}

/** The program a tool runs: whether it is here, and getting the newest. */
export function Install({ name, calls, of, program, ask }: { name: string; calls: Program; of: Resource<unknown>; program: string | null; ask: ReturnType<typeof useConfirm>['ask'] }) {
  const [release, setRelease] = useState<FoundRelease | null>(null)
  return (
    <Item icon="folderOpen" color={program ? TINT.green : TINT.grey} title={program ? 'Installed' : 'Not installed'} detail={program ?? 'Find the newest release to install it'} end={
      <>
        {program && <PressButton testId={`check-${name}`} kind="quiet" onPress={() => void of.run('Checking', () => calls.check())}>Check</PressButton>}
        <PressButton testId={`find-${name}`} onPress={() => void of.run('Looking for the newest release', async () => setRelease(await calls.findRelease()))}>Find the newest</PressButton>
        {release && (
          <PressButton testId={`install-${name}`} kind="primary" onPress={() => ask({ title: `Download ${name} ${release.version}?`, detail: `${release.size}. Its checksum is ${release.sha256.slice(0, 16)}…`, yes: 'Download and install', go: () => void of.run('Installing', () => calls.install(release.version)) })}>{`Install ${release.version}`}</PressButton>
        )}
      </>
    } />
  )
}

export function WebPage({ api }: PageProps) {
  const web = useResource(() => api.agentBrowser.read())
  const confirm = useConfirm()
  return (
    <>
      <Read of={web}>
        {page => (
          <Lists>
            <Section title="Browser" note={page.browser ?? undefined}>
              <Item icon="explore" color={TINT.blue} title="Use a browser" detail="Open and work in web pages" end={
                <Switch testId="browser-on" label="Browser" on={page.enabled} onChange={on => void web.run('Saving', () => api.agentBrowser.setEnabled(on))} />
              } />
              <Item icon="bell" color={TINT.orange} title="Act without asking" detail="Skip the question before most actions" end={
                <Switch testId="browser-auto" label="Without asking" on={page.auto} onChange={on => void web.run('Saving', () => api.agentBrowser.setAuto(on))} />
              } />
              <Item icon="eye" color={TINT.teal} title="Show its window" detail="Watch it work instead of hiding it" end={
                <Switch testId="browser-headed" label="Window" on={page.headed} onChange={on => void web.run('Saving', () => api.agentBrowser.setHeaded(on))} />
              } />
            </Section>
            <Section title="Your own browser" note={page.yours ? 'It can use only the tabs it opens and the tabs you share. Signing in and paying are always left to you.' : undefined}>
              <Item icon="explore" color={TINT.blue} title="Use my browser" detail="Work where you are signed in, through an extension" end={
                <Switch testId="browser-yours" label="My browser" on={page.yours} onChange={on => void web.run('Saving', () => api.agentBrowser.setYours(on))} />
              } />
              {page.yours && page.browsers.length > 1 && (
                <Item icon="explore" color={TINT.teal} title="Which one" end={
                  <Choice testId="browser-which" options={page.browsers} value={page.chosen || page.browsers[0]!} onPick={name => void web.run('Saving', async () => api.agentBrowser.choose(name))} />
                } />
              )}
              {page.yours && (
                <Item icon="folderOpen" color={page.connected.length ? TINT.green : TINT.grey} title={page.connected.length ? `Connected to ${page.connected.join(', ')}` : 'Add the extension once'} detail={page.connected.length ? undefined : `On your browser's extensions page, turn on Developer mode, press Load unpacked and choose ${page.extension}`} end={
                  <PressButton testId="browser-look" kind="quiet" onPress={() => void web.run('Looking', async () => {})}>Check again</PressButton>
                } />
              )}
            </Section>
            <Section title="Allowed sites" note="Empty allows any site">
              <Pad>
                <Keep key={page.allowedDomains} testId="domains" width={556} label="Allowed sites" initial={page.allowedDomains} placeholder="example.com, docs.rs" action="Save" onKeep={text => void web.run('Saving', () => api.agentBrowser.setAllowedDomains(text.trim()))} />
              </Pad>
            </Section>
            <Section title="Program">
              <Install name="the browser" calls={api.agentBrowser} of={web} program={page.program} ask={confirm.ask} />
            </Section>
          </Lists>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
