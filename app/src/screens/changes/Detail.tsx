// The picked file's diff, or the words that say why there is none.
import { Patch } from '../../ui/patch'
import { Text } from '../../ui/text'
import { keyOf, type ChangesState } from './store'
import { fill } from '../../ui/layout'

export function Detail({ state }: { state: ChangesState }) {
  const { picked, diff } = state
  const quiet = !picked ? 'Pick a file to see what changed.' : !diff ? 'Reading…' : 'note' in diff ? diff.note : null
  if (!picked || quiet !== null) {
    return (
      <div style={{ display: 'flex', flexGrow: 1, alignItems: 'center', justifyContent: 'center', padding: 24 }}>
        <Text testId="diff-note" tone="subtle">{quiet ?? ''}</Text>
      </div>
    )
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      {diff && 'patch' in diff && <Patch key={keyOf(picked)} testId="diff" patch={diff.patch} scroll />}
    </div>
  )
}
