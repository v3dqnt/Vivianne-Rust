// What stands between the transcript and the message box: a sign-in that is waited for, the newest run's undo, and the
// thread's figures.
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { ThreadState, ThreadStore } from './store'

export function Standing({ state, store }: { state: ThreadState; store: ThreadStore }) {
  const { colors } = useLook()
  const figures = [state.figures?.branch, state.figures?.usage, state.figures?.plan].filter(Boolean).join(' · ')
  const undo = state.undoable && !state.running
  if (!state.signIn && !undo && !figures) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {state.signIn && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10, borderRadius: radius.surface, borderWidth: 1, borderColor: colors.hairlineStrong }}>
          <Text>{`${state.signIn.name} is not signed in. Run this in a terminal:`}</Text>
          <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 13 }}>{state.signIn.command}</text>
          <div style={{ display: 'flex', flexDirection: 'row' }}>
            <PressButton testId="signed-in" onPress={store.signedIn}>I have signed in</PressButton>
          </div>
        </div>
      )}
      {(undo || figures) && (
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
            <Text size="xs" tone="subtle" oneLine>{figures}</Text>
          </div>
          {undo && <PressButton testId="undo-run" kind="quiet" onPress={store.askUndo}>Undo the run</PressButton>}
        </div>
      )}
    </div>
  )
}
