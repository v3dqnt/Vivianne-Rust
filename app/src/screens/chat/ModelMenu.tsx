// Which model answers: the button names it, over a list that is searched, with the way to Settings under it.
import { useEffect, useRef, useState } from 'react'
import { Button, useGpuixRequired, type PublicInstance } from '@gpuix/react'
import type { ModelChoice } from '../../bridge'
import { Floating, useOpener } from '../../ui/floating'
import { Menu, type MenuEntry } from '../../ui/menu'
import { Icon } from '../../ui/icon'
import { MenuButton } from '../../ui/menuButton'
import { radius, useLook } from '../../ui/theme'
import type { ThreadState, ThreadStore } from './store'

const WIDTH = 380
const HEIGHT = 320
/** The longest model name shown on the button before it is cut. */
const NAMED = 24

const shortened = (name: string) => {
  const line = name.split(/\s+/).filter(Boolean).join(' ')
  const letters = [...line]
  return letters.length <= NAMED ? line : `${letters.slice(0, NAMED).join('').trimEnd()}…`
}

/** For a coding agent: which of its own models it works with. */
export function AgentModelMenu({ state, store }: { state: ThreadState; store: ThreadStore }) {
  const agent = state.agent
  if (!agent) return null
  const entries: MenuEntry[] = agent.models.length === 0
    ? [{ heading: 'Send a message first: the agent lists its models when it starts' }]
    : agent.models.map(model => ({ id: `agent-${model.id}`, label: model.name, checked: model.id === agent.current, onPress: () => store.pickAgentModel(model.id) }))
  return <Menu side="top" align="end" wide entries={entries} trigger={(press, open) => <MenuButton testId="agent-model" label={shortened(agent.label)} tip="The agent's own model" open={open} press={press} />} />
}

export function ModelMenu({ state, store, onSettings }: { state: ThreadState; store: ThreadStore; onSettings?: () => void }) {
  const { scale } = useLook()
  const open = state.picker !== null
  const opener = useOpener(open, next => (next ? store.openPicker() : store.closePicker()))
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'end', justifyContent: 'center', height: 30 * scale, paddingLeft: 12 * scale, paddingRight: 12 * scale }}>
      <MenuButton testId="model" label={shortened(state.model ?? 'Model')} tip="Model" caret={false} open={open} press={opener.press} />
      {open && (
        <Floating role="dialog" testId="model-list" side="top" align="end" width={WIDTH} padding={0} onEscape={store.closePicker} onOutside={opener.outside}>
          <List choices={state.picker!.choices} store={store} onSettings={onSettings} />
        </Floating>
      )}
    </div>
  )
}

function List({ choices, store, onSettings }: { choices: ModelChoice[]; store: ThreadStore; onSettings?: () => void }) {
  const { colors, scale, font } = useLook()
  const renderer = useGpuixRequired()
  const search = useRef<PublicInstance>(null)
  const [wanted, setWanted] = useState('')
  const [at, setAt] = useState(0)
  useEffect(() => void (search.current && renderer.focusElement?.(search.current.id)), [renderer])
  const matching = choices.filter(choice => `${choice.name} ${choice.provider} ${choice.id}`.toLowerCase().includes(wanted.trim().toLowerCase()))
  const marked = Math.min(at, Math.max(matching.length - 1, 0))
  const row = 28 * scale
  const take = (choice?: ModelChoice) => choice && store.selectModel(choice.provider, choice.id)
  return (
    <div style={{ display: 'flex', flexDirection: 'column' }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 34 * scale, paddingLeft: 12, paddingRight: 12, borderBottomWidth: 1, borderColor: colors.hairline }}>
        <Icon name="search" color={colors.inkMuted} size={13 * scale} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <input
            ref={search}
            testId="model-search"
            aria-label="Search models"
            value={wanted}
            placeholder="Search models"
            onChange={event => {
              setWanted(event.value ?? '')
              setAt(0)
            }}
            onSubmit={() => take(matching[marked])}
            onKeyDown={event => {
              if (event.key === 'down') setAt(Math.min(marked + 1, matching.length - 1))
              else if (event.key === 'up') setAt(Math.max(marked - 1, 0))
              else if (event.key === 'escape') store.closePicker()
            }}
            theme={{ caret: colors.accentText }}
            style={{ color: colors.ink, fontFamily: font, fontSize: 14 * scale, lineHeight: 20 * scale }}
          />
        </div>
      </div>
      {matching.length === 0 ? (
        <div style={{ display: 'flex', padding: 12 }}>
          <text style={{ color: colors.ink, fontSize: 14 * scale }}>No models found. Save a provider key in Settings.</text>
        </div>
      ) : (
        <virtual-list estimatedItemHeight={row} style={{ width: '100%', height: Math.min(HEIGHT, matching.length * row + 8), scrollbarColor: colors.hairlineStrong }}>
          {matching.map((choice, index) => (
            <div key={`${choice.provider}-${choice.id}`} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 4, paddingRight: 4, paddingTop: index === 0 ? 4 : 0, paddingBottom: index === matching.length - 1 ? 4 : 0 }}>
              <Button
                testId={`model-${choice.provider}-${choice.id}`}
                aria-label={`${choice.name}, ${choice.provider}`}
                aria-selected={index === marked}
                onClick={() => take(choice)}
                style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 * scale, height: row, flexShrink: 0, paddingLeft: 11, paddingRight: 11, borderRadius: radius.control, cursor: 'pointer', backgroundColor: wanted && index === marked ? colors.surface3 : 'transparent', hover: { backgroundColor: colors.surface3 } }}
              >
                <text style={{ color: colors.ink, fontSize: 14 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{choice.name}</text>
                <text style={{ color: colors.inkMuted, fontSize: 12 * scale, whiteSpace: 'nowrap' }}>{choice.provider}</text>
              </Button>
            </div>
          ))}
        </virtual-list>
      )}
      <div style={{ display: 'flex', flexDirection: 'column', padding: 4, borderTopWidth: 1, borderColor: colors.hairline }}>
        <Button
          testId="manage-models"
          aria-label="Manage models in Settings"
          onClick={() => {
            store.closePicker()
            onSettings?.()
          }}
          style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 6 * scale, height: 28 * scale, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
        >
          <Icon name="settings" color={colors.ink} size={14 * scale} />
          <text style={{ color: colors.ink, fontSize: 14 * scale }}>Manage models in Settings</text>
        </Button>
      </div>
    </div>
  )
}
