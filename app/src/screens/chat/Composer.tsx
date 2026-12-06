// The message box: Enter sends or takes what is offered, Shift+Enter starts a line. Over it, what `@` and `/` offer and
// the files that go along; under it, the approval mode, the model and Send.
import { useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { useGpuixRequired, type PublicInstance } from '@gpuix/react'
import type { Asked } from '../../bridge'
import { IconButton } from '../../ui/button'
import { AccessMenu, PlanChip } from './AccessMenu'
import { MessageBoxContext } from '../../ui/messageBox'
import { lifted, paper, ring } from '../../ui/raised'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Attachments } from './Attachments'
import { AgentModelMenu, ModelMenu } from './ModelMenu'
import { Offered } from './Offered'
import { ProjectMenu, type Place } from './ProjectMenu'
import { ThinkingMenu } from './ThinkingMenu'
import { QuoteCards } from './QuoteCards'
import type { ThreadState, ThreadStore } from './store'

const PLACEHOLDER = 'Message Vivianne…'
const PLAN_PLACEHOLDER = 'Describe your task to generate a plan'

export function Composer({ state, store, onNewThread, onSettings, place, under }: {
  onSettings?: () => void
  place?: Place
  state: ThreadState
  store: ThreadStore
  onNewThread?: () => void
  /** Drawn under the box. `fill` puts words in it and leaves the caret there. */
  under?: (fill: (text: string) => void) => ReactNode
}) {
  const look = useLook()
  const { colors, scale, font, dark } = look
  const renderer = useGpuixRequired()
  const input = useRef<PublicInstance>(null)
  const box = useContext(MessageBoxContext)?.current
  // A line around the box while the caret is in it, so it is plain where typing goes.
  const [typing, setTyping] = useState(false)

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

  // A thread nothing has been said in is there to be typed into.
  useEffect(() => {
    if (store.snapshot().items.length === 0 && input.current) renderer.focusElement?.(input.current.id)
  }, [store, renderer])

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
  const canSend = state.draft.trim() !== '' || state.attachments.length > 0
  const fill = (text: string) => {
    store.setDraft(text)
    if (input.current) renderer.focusElement?.(input.current.id)
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
      {/* It stands off the page by its shadow; a thin line joins it while it is being typed into. */}
      <div
        testId="composer-card"
        onFileDrop={event => store.addAttachments(event.paths ?? [])}
        style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 12, paddingRight: 12, paddingTop: 12, paddingBottom: 10, borderRadius: radius.composer + 4, backgroundColor: paper(look), boxShadow: typing ? [ring(colors.hairlineStrong), ...lifted(dark)] : lifted(dark) }}
      >
        {state.problem && <Text testId="composer-problem" tone="danger">{state.problem}</Text>}
        {state.quotes.length > 0 && <QuoteCards quotes={state.quotes} onRemove={store.unquote} />}
        {state.attachments.length > 0 && <Attachments files={state.attachments.map(path => state.files[path]!)} onRemove={store.detach} />}
        {state.offered.length > 0 && <Offered state={state} onTake={take} />}
        {/* The text starts over the words of the row under it. */}
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 8, paddingRight: 8, paddingTop: 6, paddingBottom: 10 }}>
        <textarea
          ref={input}
          testId="composer"
          aria-label="Message"
          value={state.draft}
          placeholder={state.controls.mode === 'plan' ? PLAN_PLACEHOLDER : PLACEHOLDER}
          minRows={1}
          maxRows={8}
          onFocus={() => setTyping(true)}
          onBlur={() => setTyping(false)}
          onChange={event => store.setDraft(event.value ?? '')}
          onSubmit={() => (state.offered.length > 0 ? take() : store.send())}
          onKeyDown={event => {
            if (store.snapshot().offered.length === 0) return
            if (event.key === 'down') store.move(1)
            else if (event.key === 'up') store.move(-1)
            else if (event.key === 'escape') store.dismiss()
          }}
          theme={{ caret: colors.accentText, textMuted: colors.inkSubtle, textFaint: colors.inkSubtle, textDim: colors.inkSubtle }}
          style={{ color: colors.ink, fontFamily: font, fontSize: 15 * scale, lineHeight: 22 * scale }}
        />
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, minWidth: 0 }}>
            <IconButton testId="attach" icon="plus" label="Attach files" box={28 * scale} glyph={16 * scale} onPress={() => void attach()} />
            <AccessMenu state={state} store={store} />
            {state.controls.mode === 'plan' && <PlanChip onLeave={store.leavePlan} />}
            {place && <ProjectMenu place={place} branch={state.figures?.branch ?? null} />}
          </div>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 2 }}>
            <ThinkingMenu state={state} store={store} />
            <ModelMenu state={state} store={store} onSettings={onSettings} />
            <AgentModelMenu state={state} store={store} />
            <IconButton testId="voice" icon="mic" label="Voice input is not available yet" box={28 * scale} glyph={16 * scale} disabled onPress={() => {}} />
            {state.running ? (
              <IconButton testId="stop" icon="stop" label="Stop" primary round box={28 * scale} glyph={16 * scale} onPress={store.stop} />
            ) : (
              <IconButton testId="send" icon="arrowUp" label="Send" primary round box={28 * scale} glyph={16 * scale} disabled={!canSend} onPress={store.send} />
            )}
          </div>
        </div>
      </div>
      {under?.(fill)}
    </div>
  )
}
