// The picked file's diff, or the words that say why there is none.
import { Nothing } from '../../ui/panes'
import { Patch } from '../../ui/patch'
import { keyOf, type ChangesState } from './store'
import { fill } from '../../ui/layout'

export function Detail({ state }: { state: ChangesState }) {
  const { picked, diff } = state
  const quiet = !picked ? 'Pick a file to see what changed.' : !diff ? 'Reading…' : 'note' in diff ? diff.note : null
  if (!picked || quiet !== null) {
    return (
      <div testId="diff-note" style={{ display: 'flex', flexDirection: 'column', flexGrow: 1 }}>
        <Nothing title={quiet ?? ''} />
      </div>
    )
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, paddingTop: 8, paddingBottom: 8 }}>
      {diff && 'patch' in diff && <Patch key={keyOf(picked)} testId="diff" patch={diff.patch} scroll />}
    </div>
  )
}
