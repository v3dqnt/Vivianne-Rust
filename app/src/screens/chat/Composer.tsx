// The message box: Enter sends, Shift+Enter starts a line. Under it, the approval mode and the model.
import type { Mode } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { ThreadState, ThreadStore } from './store'

const MODES: { mode: Mode; label: string }[] = [
  { mode: 'ask', label: 'Ask' },
  { mode: 'auto', label: 'Auto' },
  { mode: 'plan', label: 'Plan' },
]

export function Composer({ state, store }: { state: ThreadState; store: ThreadStore }) {
  const { colors, scale, font } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12, borderRadius: radius.composer, borderWidth: 1, borderColor: colors.hairline, backgroundColor: colors.surface1 }}>
      {state.problem && <Text testId="composer-problem" tone="danger">{state.problem}</Text>}
      <textarea
        testId="composer"
        aria-label="Message"
        value={state.draft}
        placeholder="Ask anything"
        minRows={1}
        maxRows={8}
        onChange={event => store.setDraft(event.value ?? '')}
        onSubmit={store.send}
        theme={{ caret: colors.accentText }}
        style={{ color: colors.ink, fontFamily: font, fontSize: 15 * scale, lineHeight: 22 * scale }}
      />
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
        {MODES.map(({ mode, label }) => (
          <PressButton key={mode} testId={`mode-${mode}`} kind="quiet" selected={state.controls.mode === mode} onPress={() => store.setMode(mode)}>{label}</PressButton>
        ))}
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0, justifyContent: 'end' }}>
          {state.model && <Text size="xs" tone="subtle" oneLine>{state.model}</Text>}
        </div>
        {state.running ? (
          <PressButton testId="stop" onPress={store.stop}>Stop</PressButton>
        ) : (
          <PressButton testId="send" kind="primary" onPress={store.send}>Send</PressButton>
        )}
      </div>
    </div>
  )
}
