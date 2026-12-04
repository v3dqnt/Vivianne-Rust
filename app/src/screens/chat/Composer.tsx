// The message box: Enter sends or takes what is offered, Shift+Enter starts a line. Over it, what `@` and `/` offer and
// the files that go along; under it, the approval mode, the model and Send.
import { useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { useGpuixRequired, type PublicInstance } from '@gpuix/react'
import type { Asked, Mode } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { MessageBoxContext } from '../../ui/messageBox'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Attachments } from './Attachments'
import { Offered } from './Offered'
import { QuoteCards } from './QuoteCards'
import type { ThreadState, ThreadStore } from './store'

const PLACEHOLDER = 'Message Vivianne…'
const PLAN_PLACEHOLDER = 'Describe your task to generate a plan'

const MODES: { mode: Mode; label: string }[] = [
  { mode: 'ask', label: 'Ask' },
  { mode: 'auto', label: 'Auto' },
  { mode: 'plan', label: 'Plan' },
]

export function Composer({ state, store, onNewThread, under }: {
  state: ThreadState
  store: ThreadStore
  onNewThread?: () => void
  /** Drawn under the box. `fill` puts words in it and leaves the caret there. */
  under?: (fill: (text: string) => void) => ReactNode
}) {
  const { colors, scale, font } = useLook()
  const renderer = useGpuixRequired()
  const input = useRef<PublicInstance>(null)
  const box = useContext(MessageBoxContext)?.current

  useEffect(() => {
    if (!box) return
    const focus = () => void (input.current && renderer.focusElement?.(input.current.id))
    box.focus = focus
    if (box.wanted) {
      box.wanted = false
      focus()
    }
    return () => {
      if (box.focus === focus) box.focus = null
    }
  }, [box, renderer])

  // Quoting, and sending a plan back, leave the caret in the box.
  const asked = useRef(state.focus)
  useEffect(() => {
    if (state.focus !== asked.current && input.current) renderer.focusElement?.(input.current.id)
    asked.current = state.focus
  }, [state.focus, renderer])

  const attach = async () => {
    const paths = await renderer.promptForPaths?.({ files: true, multiple: true })
    if (paths) store.addAttachments(paths)
  }
  const done = (asked: Asked | null) => {
    if (asked?.kind === 'pick_files') void attach()
    else if (asked?.kind === 'new_thread') onNewThread?.()
  }
  const take = (at?: number) => done(store.accept(at))
  const [focused, setFocused] = useState(false)
  const canSend = state.draft.trim() !== '' || state.attachments.length > 0
  const fill = (text: string) => {
    store.setDraft(text)
    if (input.current) renderer.focusElement?.(input.current.id)
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {state.offered.length > 0 && <Offered state={state} onTake={take} />}
      {/* The border is as wide focused or not, so nothing shifts. */}
      <div
        testId="composer-card"
        onFileDrop={event => store.addAttachments(event.paths ?? [])}
        style={{ display: 'flex', flexDirection: 'column', gap: 4, paddingLeft: 14, paddingRight: 14, paddingTop: 12, paddingBottom: 8, borderRadius: radius.composer, borderWidth: 2, borderColor: focused ? colors.accentText : colors.hairlineStrong, backgroundColor: colors.surface1 }}
      >
        {state.problem && <Text testId="composer-problem" tone="danger">{state.problem}</Text>}
        {state.quotes.length > 0 && <QuoteCards quotes={state.quotes} onRemove={store.unquote} />}
        {state.attachments.length > 0 && <Attachments paths={state.attachments} onRemove={store.detach} />}
        <textarea
          ref={input}
          testId="composer"
          aria-label="Message"
          value={state.draft}
          placeholder={state.controls.mode === 'plan' ? PLAN_PLACEHOLDER : PLACEHOLDER}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          minRows={1}
          maxRows={8}
          onChange={event => store.setDraft(event.value ?? '')}
          onSubmit={() => (state.offered.length > 0 ? take() : store.send())}
          onKeyDown={event => {
            if (store.snapshot().offered.length === 0) return
            if (event.key === 'down') store.move(1)
            else if (event.key === 'up') store.move(-1)
            else if (event.key === 'escape') store.dismiss()
          }}
          theme={{ caret: colors.accentText }}
          style={{ color: colors.ink, fontFamily: font, fontSize: 15 * scale, lineHeight: 22 * scale }}
        />
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2 }}>
          <IconButton testId="attach" icon="plus" label="Attach files" onPress={() => void attach()} />
          {MODES.map(({ mode, label }) => (
            <PressButton key={mode} testId={`mode-${mode}`} kind="quiet" selected={state.controls.mode === mode} onPress={() => store.setMode(mode)}>{label}</PressButton>
          ))}
          <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }} />
          <PressButton testId="model" kind="quiet" label="Choose the model and how hard it thinks" onPress={store.openPicker}>
            {`${state.model ?? 'Model'} · thinking ${state.thinking}`}
          </PressButton>
          <IconButton testId="voice" icon="mic" label="Voice input is not available yet" disabled onPress={() => {}} />
          {state.running ? (
            <IconButton testId="stop" icon="square" label="Stop" primary onPress={store.stop} />
          ) : (
            <IconButton testId="send" icon="arrowUp" label="Send" primary disabled={!canSend} onPress={store.send} />
          )}
        </div>
      </div>
      {under?.(fill)}
    </div>
  )
}
