// The message box: Enter sends or takes what is offered, Shift+Enter starts a line. Over it, what `@` and `/` offer and
// the files that go along; under it, the approval mode, the model and Send.
import { useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { useGpuixRequired, type PublicInstance } from '@gpuix/react'
import { voice as speech, type Asked } from '../../bridge'
import { IconButton } from '../../ui/button'
import { AccessMenu, PlanChip } from './AccessMenu'
import { MessageBoxContext } from '../../ui/messageBox'
import { ring } from '../../ui/raised'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { LEADING, TYPE } from '../../ui/typeset'
import { Attachments } from './Attachments'
import { ConsultButton, consulting } from './ConsultButton'
import { ModelMenu } from './ModelMenu'
import { Offered } from './Offered'
import type { Place } from './ProjectMenu'
import { Queued } from './Queued'
import { QuoteCards } from './QuoteCards'
import type { ThreadState, ThreadStore } from './store'
import { LiveCall } from './LiveCall'
import { REACH, Waveform } from './Waveform'
import { createVoice } from './voice'
import { helpers } from './voiceHelpers'

const PLACEHOLDER = 'Message Vivianne…'
/** A thread nothing has been said in says what the box can do beyond words. */
const FIRST_PLACEHOLDER = 'Message Vivianne…  @ adds a file, / runs a command'
/** While a run goes, what is sent waits for it to end. */
const RUNNING_PLACEHOLDER = 'Queue a message for when the agent is done…'
const PLAN_PLACEHOLDER = 'Describe your task to generate a plan'

export function Composer({ state, store, onNewThread, onSettings, place, under, name }: {
  /** Who is written to, when it is not Vivianne. */
  name?: string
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
  // A line around the box while the caret is in it, so it is plain where typing goes.
  const [typing, setTyping] = useState(false)
  // Speaking: dictation fills the draft, live is a spoken conversation that works through this thread.
  const voice = useMemo(() => createVoice(store, speech, helpers), [store])
  const speaking = useSyncExternalStore(voice.subscribe, voice.snapshot)
  useEffect(() => () => void (voice.snapshot().mode !== 'off' && speech.stop()), [voice])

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
    <div style={{ display: 'flex', flexDirection: 'column', gap: 18, paddingTop: speaking.mode === 'live' ? (REACH - 18) * scale : 0 }}>
      <div style={{ position: 'relative', display: 'flex', flexDirection: 'column' }}>
      {/* During a live call light comes up out of the top of the box. */}
      {speaking.mode === 'live' && <Waveform ready={speaking.ready} working={state.running} loudness={voice.loudness} />}
      {/* Flat: a step of tone off the page and a hairline drawn by the shadow, brighter while it is typed into. */}
      <div
        testId="composer-card"
        onFileDrop={event => store.addAttachments(event.paths ?? [])}
        style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 12, paddingRight: 12, paddingTop: 12, paddingBottom: 10, borderRadius: radius.composer, backgroundColor: colors.surface1, boxShadow: [ring(typing ? colors.hairlineStrong : colors.hairline)] }}
      >
        {state.problem && <Text testId="composer-problem" tone="danger">{state.problem}</Text>}
        {state.quotes.length > 0 && <QuoteCards quotes={state.quotes} onRemove={store.unquote} />}
        {state.attachments.length > 0 && <Attachments files={state.attachments.map(path => state.files[path]!)} onRemove={store.detach} />}
        {state.offered.length > 0 && <Offered state={state} onTake={take} />}
        {state.queued.length > 0 && <Queued messages={state.queued} onReadNow={store.readNow} onRemove={store.unqueue} />}
        {speaking.mode === 'live' ? (
          <LiveCall
            call={speaking}
            working={state.running}
            onEnd={voice.toggleLive}
            controls={
              <>
                <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
                  <AccessMenu state={state} store={store} />
                </div>
                {state.controls.mode === 'plan' && <PlanChip onLeave={store.leavePlan} />}
                <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
                  <ModelMenu state={state} store={store} onSettings={onSettings} />
                </div>
              </>
            }
          />
        ) : (
          <>
        {/* The text starts over the words of the row under it. */}
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 8, paddingRight: 8, paddingTop: 6, paddingBottom: 10 }}>
        <textarea
          ref={input}
          testId="composer"
          aria-label="Message"
          value={state.draft}
          placeholder={state.controls.mode === 'plan' ? PLAN_PLACEHOLDER : state.running ? RUNNING_PLACEHOLDER : name ? `Message ${name}…` : state.items.length === 0 ? FIRST_PLACEHOLDER : PLACEHOLDER}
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
          style={{ color: colors.ink, fontFamily: font, fontSize: TYPE.body * scale, lineHeight: Math.round(TYPE.body * LEADING.body) * scale }}
        />
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          {/* When the box is narrow the left side gives way: its words shrink, the project's first, and what still does not
              fit is cut at the group's edge, so nothing is drawn over the model or the send button. */}
          <div testId="composer-left" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, minWidth: 0, flexShrink: 1, overflow: 'hidden' }}>
            <IconButton testId="attach" icon="plus" label="Attach files" box={28 * scale} glyph={16 * scale} onPress={() => void attach()} />
            <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
              <AccessMenu state={state} store={store} />
            </div>
            {state.controls.mode === 'plan' && <PlanChip onLeave={store.leavePlan} />}
          </div>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 2 }}>
            <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
              <ModelMenu state={state} store={store} onSettings={onSettings} />
            </div>
            <IconButton testId="voice" icon="mic" label={speaking.mode === 'dictating' ? 'Stop dictating' : 'Dictate'} selected={speaking.mode === 'dictating'} box={28 * scale} glyph={16 * scale} disabled={speaking.mode === 'live' || speaking.mode === 'stopping'} onPress={voice.toggleDictation} />
            <IconButton testId="live" icon="audioLines" label={speaking.mode === 'live' ? 'End the conversation' : 'Talk with Vivianne'} selected={speaking.mode === 'live'} box={28 * scale} glyph={16 * scale} disabled={speaking.mode === 'dictating' || speaking.mode === 'stopping'} onPress={voice.toggleLive} />
            {state.running && consulting(state.items) ? (
              <ConsultButton who={consulting(state.items)!} box={28 * scale} onStop={store.stop} />
            ) : state.running ? (
              <IconButton testId="stop" icon="stop" label="Stop" primary round box={28 * scale} glyph={16 * scale} onPress={store.stop} />
            ) : (
              <IconButton testId="send" icon="arrowUp" label="Send" primary round box={28 * scale} glyph={16 * scale} disabled={!canSend} onPress={store.send} />
            )}
          </div>
        </div>
          </>
        )}
      </div>
      </div>
      {under?.(fill)}
    </div>
  )
}
