// Computer use: whether the agent may see and operate desktop apps.
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Item, Lists, Pad, Section, TINT } from '../List'
import { Install } from './Web'

export function ComputerPage({ api }: PageProps) {
  const computer = useResource(() => api.computerUse.read())
  const confirm = useConfirm()
  return (
    <>
      <Read of={computer}>
        {page => (
          <Lists>
            <Section title="Access">
              <Item icon="frame" color={TINT.indigo} title="Use this computer" detail="See the screen, move the mouse, type" end={
                <Switch testId="computer-on" label="Computer use" on={page.enabled} onChange={on => void computer.run('Saving', () => api.computerUse.setEnabled(on))} />
              } />
              <Item icon="bell" color={TINT.orange} title="Act without asking" detail="Skip the question before each action" end={
                <Switch testId="computer-auto" label="Without asking" on={page.auto} onChange={on => void computer.run('Saving', () => api.computerUse.setAuto(on))} />
              } />
            </Section>
            <Section title="Command bar" note="Press it in any program to type a request. Takes effect after a restart. Empty restores Ctrl+Space">
              <Pad>
                <Keep key={page.shortcut} testId="computer-shortcut" width={556} label="Command bar shortcut" initial={page.shortcut} placeholder="Ctrl+Space" action="Save" onKeep={text => void computer.run('Saving', async () => api.computerUse.setShortcut(text.trim()))} />
              </Pad>
            </Section>
            <Section title="Program">
              <Install name="computer use" calls={api.computerUse} of={computer} program={page.program} ask={confirm.ask} />
            </Section>
          </Lists>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
