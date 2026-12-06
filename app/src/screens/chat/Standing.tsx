// What stands between the transcript and the message box: a sign-in that is waited for and the newest run's undo.
import { useState } from 'react'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { paper, raised } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import { SignInBox } from '../panels/SignInBox'
import type { ThreadState, ThreadStore } from './store'

export function Standing({ state, store, folder }: { state: ThreadState; store: ThreadStore; folder?: string }) {
  const look = useLook()
  const { colors, dark } = look
  const [signingIn, setSigningIn] = useState(false)
  const undo = state.undoable && !state.running
  if (!state.signIn && !undo) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {state.signIn && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 14, borderRadius: radius.composer, backgroundColor: paper(look), boxShadow: raised(dark) }}>
          <Text>{`${state.signIn.name} is not signed in. Run this in a terminal:`}</Text>
          <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 13 }}>{state.signIn.command}</text>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            {folder && <PressButton testId="sign-in-here" onPress={() => setSigningIn(true)}>Sign in here</PressButton>}
            <PressButton testId="signed-in" onPress={store.signedIn}>I have signed in</PressButton>
          </div>
          {signingIn && folder && (
            <SignInBox name={state.signIn.name} command={state.signIn.command} folder={folder} onClose={() => setSigningIn(false)} onDone={() => {
              setSigningIn(false)
              store.signedIn()
            }} />
          )}
        </div>
      )}
      {undo && (
        <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
          <PressButton testId="undo-run" kind="quiet" onPress={store.askUndo}>Undo the run</PressButton>
        </div>
      )}
    </div>
  )
}

/** Under the message box of a begun thread, quietly: a coding agent's plan limits, and what the thread has used. */
export function Figures({ state }: { state: ThreadState }) {
  return (
    <div testId="figures" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8, height: 18, flexShrink: 0, paddingLeft: 4, paddingRight: 4 }}>
      <Text size="xs" tone="subtle" oneLine>{state.figures?.plan ?? ''}</Text>
      <Text size="xs" tone="subtle" oneLine>{state.figures?.usage ?? ''}</Text>
    </div>
  )
}
