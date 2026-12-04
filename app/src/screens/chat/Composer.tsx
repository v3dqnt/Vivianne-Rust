// The message box: Enter sends or takes what is offered, Shift+Enter starts a line. Over it, what `@` and `/` offer and
// the files that go along; under it, the approval mode, the model and Send.
import { useContext, useEffect, useRef, type ReactNode } from 'react'
import { useGpuixRequired, type PublicInstance } from '@gpuix/react'
import type { Asked, Mode } from '../../bridge'
import { PressButton } from '../../ui/button'
import { MessageBoxContext } from '../../ui/messageBox'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Attachments } from './Attachments'
import { Offered } from './Offered'
import { QuoteCards } from './QuoteCards'
import type { ThreadState, ThreadStore } from './store'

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

  // Quoting leaves the caret in the box, to answer under it.
  const quoted = useRef(state.quotes.length)
  useEffect(() => {
    if (state.quotes.length > quoted.current && input.current) renderer.focusElement?.(input.current.id)
    quoted.current = state.quotes.length
  }, [state.quotes.length, renderer])

  const attach = async () => {
    const paths = await renderer.promptForPaths?.({ files: true, multiple: true })
    if (paths) store.addAttachments(paths)
  }
  const done = (asked: Asked | null) => {
    if (asked?.kind === 'pick_files') void attach()
    else if (asked?.kind === 'new_thread') onNewThread?.()
  }
  const take = (at?: number) => done(store.accept(at))
  const fill = (text: string) => {
    store.setDraft(text)
    if (input.current) renderer.focusElement?.(input.current.id)
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {state.offered.length > 0 && <Offered state={state} onTake={take} />}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12, borderRadius: radius.composer, borderWidth: 1, borderColor: colors.hairline, backgroundColor: colors.surface1 }}>
        {state.problem && <Text testId="composer-problem" tone="danger">{state.problem}</Text>}
        {state.quotes.length > 0 && <QuoteCards quotes={state.quotes} onRemove={store.unquote} />}
        {state.attachments.length > 0 && <Attachments paths={state.attachments} onRemove={store.detach} />}
        <textarea
          ref={input}
          testId="composer"
          aria-label="Message"
          value={state.draft}
          placeholder="Ask anything"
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
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
          {MODES.map(({ mode, label }) => (
            <PressButton key={mode} testId={`mode-${mode}`} kind="quiet" selected={state.controls.mode === mode} onPress={() => store.setMode(mode)}>{label}</PressButton>
          ))}
          <PressButton testId="attach" kind="quiet" label="Attach files" onPress={() => void attach()}>Attach</PressButton>
          <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }} />
          <PressButton testId="model" kind="quiet" label="Choose the model and how hard it thinks" onPress={store.openPicker}>
            {`${state.model ?? 'Model'} · thinking ${state.thinking}`}
          </PressButton>
          {state.running ? (
            <PressButton testId="stop" onPress={store.stop}>Stop</PressButton>
          ) : (
            <PressButton testId="send" kind="primary" onPress={store.send}>Send</PressButton>
          )}
        </div>
      </div>
      {under?.(fill)}
    </div>
  )
}
