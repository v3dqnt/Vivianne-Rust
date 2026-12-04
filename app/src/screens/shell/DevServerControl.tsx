// The folder's dev server in the strip: start it, or its address and Stop. Nothing for a folder with none.
import type { devServer } from '../../bridge'
import { PressButton } from '../../ui/button'
import { useResource } from '../../ui/resource'

export type DevCalls = typeof devServer

const WORDS = { stopped: 'Start dev server', crashed: 'Dev server failed', starting: 'Stop dev server', running: 'Stop' } as const

export function DevServerControl({ folder, server, openAddress, onProblem }: {
  folder: string
  server: DevCalls
  openAddress: (address: string) => void
  onProblem: (problem: string) => void
}) {
  // What the server prints arrives on its own time, so it is looked at again.
  const dev = useResource(() => server.state(folder), folder, 500)
  const state = dev.data
  if (!state) return null
  const open = (url: string) => {
    try {
      openAddress(url)
    } catch (error) {
      onProblem(error instanceof Error ? error.message : String(error))
    }
  }
  // A server that cannot start shows as failed on its button, so there is nothing more to say about it.
  return (
    <>
      {state.state === 'running' && <PressButton testId="dev-open" kind="quiet" label={`Open ${state.url} in the browser`} onPress={() => open(state.url)}>{state.url}</PressButton>}
      <PressButton testId="dev-server" kind="quiet" label={state.state === 'crashed' ? `Dev server failed: ${state.error}` : state.state === 'running' ? `Stop ${state.command}` : WORDS[state.state]} onPress={() => void dev.run('Working', () => server.toggle(folder))}>
        {WORDS[state.state]}
      </PressButton>
    </>
  )
}
