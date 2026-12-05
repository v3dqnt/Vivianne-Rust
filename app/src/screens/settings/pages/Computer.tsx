// Computer use: whether the agent may see and operate desktop apps.
import { Switch, useConfirm } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Install } from './Web'
import { Group } from '../Group'

export function ComputerPage({ api }: PageProps) {
  const computer = useResource(() => api.computerUse.read())
  const confirm = useConfirm()
  return (
    <>
      <Read of={computer}>
        {page => (
          <Group title="Computer use">
            <Line label="Let the agent use this computer's screen, mouse and keyboard">
              <Switch testId="computer-on" label="Computer use" on={page.enabled} onChange={on => void computer.run('Saving', () => api.computerUse.setEnabled(on))} />
            </Line>
            <Line label="Use it without asking each time">
              <Switch testId="computer-auto" label="Without asking" on={page.auto} onChange={on => void computer.run('Saving', () => api.computerUse.setAuto(on))} />
            </Line>
            <Install name="computer use" calls={api.computerUse} of={computer} program={page.program} ask={confirm.ask} />
          </Group>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
