// The message box: Enter sends or takes what is offered, Shift+Enter starts a line. Over it, what `@` and `/` offer and
// the files that go along; under it, the approval mode, the model and Send.
import { useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { useGpuixRequired, type PublicInstance } from '@gpuix/react'
import type { Asked } from '../../bridge'
import { IconButton } from '../../ui/button'
import { AccessMenu, PlanChip } from './AccessMenu'
import { MessageBoxContext } from '../../ui/messageBox'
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
  const [focused, setFocused] = useState(false)
  const canSend = state.draft.trim() !== '' || state.attachments.length > 0
  const fill = (text: string) => {
    store.setDraft(text)
    if (input.current) renderer.focusElement?.(input.current.id)
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
      {/* The border is as wide focused or not, so nothing shifts. */}
      <div
        testId="composer-card"
        onFileDrop={event => store.addAttachments(event.paths ?? [])}
        style={{ display: 'flex', flexDirection: 'column', gap: 4, paddingLeft: 14, paddingRight: 14, paddingTop: 12, paddingBottom: 8, borderRadius: radius.composer, borderWidth: 2, borderColor: focused ? colors.accentText : colors.hairlineStrong, backgroundColor: colors.surface1 }}
      >
        {state.problem && <Text testId="composer-problem" tone="danger">{state.problem}</Text>}
        {state.quotes.length > 0 && <QuoteCards quotes={state.quotes} onRemove={store.unquote} />}
        {state.attachments.length > 0 && <Attachments files={state.attachments.map(path => state.files[path]!)} onRemove={store.detach} />}
        {state.offered.length > 0 && <Offered state={state} onTake={take} />}
        {/* The text sits in from the card's edge as the old text box did. */}
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 8, paddingRight: 8, paddingTop: 8, paddingBottom: 4 }}>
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
          theme={{ caret: colors.accentText, textMuted: colors.inkMuted, textFaint: colors.inkMuted, textDim: colors.inkMuted }}
          style={{ color: colors.ink, fontFamily: font, fontSize: 14 * scale, lineHeight: 20 * scale }}
        />
        </div>
        {/* Sized as the old row: as tall as its model box, with small buttons centred in it. */}
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 2, minHeight: 30 * scale }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, minWidth: 0 }}>
            <IconButton testId="attach" icon="plus" label="Attach files" box={20 * scale} glyph={12 * scale} color={colors.ink} onPress={() => void attach()} />
            <AccessMenu state={state} store={store} />
            {state.controls.mode === 'plan' && <PlanChip onLeave={store.leavePlan} />}
            {place && <ProjectMenu place={place} branch={state.figures?.branch ?? null} />}
          </div>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 2 }}>
            <ThinkingMenu state={state} store={store} />
            <ModelMenu state={state} store={store} onSettings={onSettings} />
            <AgentModelMenu state={state} store={store} />
            <IconButton testId="voice" icon="mic" label="Voice input is not available yet" box={20 * scale} glyph={12 * scale} disabled onPress={() => {}} />
            {state.running ? (
              <IconButton testId="stop" icon="square" label="Stop" primary box={24 * scale} glyph={14 * scale} onPress={store.stop} />
            ) : (
              <IconButton testId="send" icon="arrowUp" label="Send" primary box={24 * scale} glyph={14 * scale} disabled={!canSend} onPress={store.send} />
            )}
          </div>
        </div>
      </div>
      {under?.(fill)}
    </div>
  )
}
