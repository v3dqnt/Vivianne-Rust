// The one model picker the whole app uses: a rail of logos down the left (one per provider with a key, one per coding
// agent), that seat's models on the right under a search box, and, only where the caller passes `effort`, the effort
// bar under them. Where effort does not apply (Settings, picking a model for a job) the bar is simply not there.
//
// Drawn only: it holds the search text, the seat being looked at and the marked row, and says what was picked.
// Smooth by construction: the list is virtual, the rail's tiles are memoized, only the seat in view is filtered
// while nothing is typed, and nothing in a row changes when the search does except which rows there are.
import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Button, useGpuixRequired, type PublicInstance } from '@gpuix/react'
import { BrandTile, ProviderTile } from './brand'
import { Icon } from './icon'
import { floating } from './raised'
import { radius, useLook } from './theme'

export interface PanelModel {
  id: string
  name: string
  /** A coding agent's own models: hovering the row (or pressing it) shows them beside it, and one is picked from there. */
  children?: PanelModel[]
}

/** One entry of the rail: a provider reached by a key, or a coding agent. */
export interface Seat {
  id: string
  name: string
  kind: 'api' | 'agent'
  /** Which logo to draw when it is not the id (a coding agent's id may be its thread's, not its brand's). */
  mark?: string
  models: PanelModel[]
}

export interface Effort {
  levels: { id: string; label: string }[]
  value: string
  onChange: (id: string) => void
}

/** What is chosen now, so its seat opens first and its row is ticked. */
export interface Chosen {
  seat: string
  model: string | null
}

const RAIL = 56
const ROW = 30
const LIST_MAX = 264

const Tile = memo(function Tile({ seat, here, onPress }: { seat: Seat; here: boolean; onPress: (id: string) => void }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', width: '100%', flexShrink: 0 }}>
      <div style={{ display: 'flex', width: 3, height: here ? 22 : 0, borderTopRightRadius: 2, borderBottomRightRadius: 2, backgroundColor: colors.accentText }} />
      <div style={{ display: 'flex', flexGrow: 1, justifyContent: 'center' }}>
    <Button
      testId={`seat-${seat.id}`}
      aria-label={seat.name}
      aria-selected={here}
      onClick={() => onPress(seat.id)}
      style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 44, height: 44, borderRadius: radius.control, cursor: 'pointer', backgroundColor: here ? colors.surface2 : 'transparent', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <div style={{ display: 'flex', pointerEvents: 'none' }}>
        {seat.kind === 'agent' ? <BrandTile id={seat.mark ?? seat.id} name={seat.name} size={28} /> : <ProviderTile id={seat.mark ?? seat.id} name={seat.name} size={28} />}
      </div>
    </Button>
      </div>
      <div style={{ display: 'flex', width: 3, flexShrink: 0 }} />
    </div>
  )
})

const Row = memo(function Row({ seat, model, current, marked, lit, same, open, onPick, onOpen }: { seat: string; model: PanelModel; current: boolean; marked: boolean; lit: boolean; /** Another model in the list is called the same: its id tells them apart. */ same: boolean; /** Its own models are showing beside it. */ open: boolean; onPick: (seat: string, model: string) => void; onOpen: (key: string | null) => void }) {
  const { colors, scale } = useLook()
  const branch = (model.children?.length ?? 0) > 0
  return (
    <Button
      testId={`model-${seat}-${model.id}`}
      aria-label={`${model.name}, ${seat}`}
      aria-selected={marked}
      aria-expanded={branch ? open : undefined}
      onMouseEnter={() => onOpen(branch ? `${seat}/${model.id}` : null)}
      // A press opens the box and never closes it: the pointer arriving already did.
      onClick={() => (branch ? onOpen(`${seat}/${model.id}`) : onPick(seat, model.id))}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, height: ROW * scale, flexShrink: 0, paddingLeft: 11, paddingRight: 11, borderRadius: radius.control, cursor: 'pointer', backgroundColor: open || (lit && marked) ? colors.surface3 : current ? colors.surface2 : 'transparent', hover: { backgroundColor: colors.surface3 } }}
    >
      <text style={{ color: colors.ink, fontSize: 14 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0, flexGrow: 1 }}>{model.name}</text>
      {same && <text style={{ color: colors.inkSubtle, fontSize: 12 * scale, whiteSpace: 'nowrap', flexShrink: 0 }}>{model.id}</text>}
      {current && <Icon name="check" color={colors.accentText} size={14 * scale} />}
      {branch && <Icon name="chevronRight" color={colors.inkSubtle} size={14 * scale} />}
    </Button>
  )
})

/** The models a coding agent offers, in a small box beside its row: the way into "Claude Code, Sonnet 5.5" without the
 * list of every model being as long as every agent's. The first entry is the agent on its own default. */
function Beside({ seat, parent, onPick }: { seat: Seat; parent: PanelModel; onPick: (seat: string, model: string, sub?: string) => void }) {
  const { colors, scale, dark, font } = useLook()
  const item = (id: string, label: string, sub?: string) => (
    <Button
      key={id}
      testId={`sub-${seat.id}-${parent.id}-${id}`}
      aria-label={`${label}, ${parent.name}`}
      onClick={() => onPick(seat.id, parent.id, sub)}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', height: ROW * scale, flexShrink: 0, paddingLeft: 11, paddingRight: 11, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <text style={{ color: colors.ink, fontSize: 14 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{label}</text>
    </Button>
  )
  // Anchored to the row's box, so it sits beside it wherever the list has scrolled to, and over everything else.
  return (
    <anchored side="right" align="start" gap={4} fit="switch" deferred priority={2} occlude style={{ backgroundColor: '#00000000', borderRadius: radius.control }}>
      <div testId="model-beside" role="menu" aria-label={`${parent.name} models`} style={{ display: 'flex', flexDirection: 'column', width: 210 * scale, padding: 4, borderRadius: radius.control, backgroundColor: colors.surface1, boxShadow: floating(dark), fontFamily: font }}>
        <text testId="model-crumb" style={{ color: colors.inkSubtle, fontSize: 12 * scale, paddingLeft: 11, paddingTop: 4, paddingBottom: 4, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{`${seat.name} › ${parent.name}`}</text>
        {item('default', 'Default model')}
        {(parent.children ?? []).map(child => item(child.id, child.name, child.id))}
      </div>
    </anchored>
  )
}

/** The effort bar: a track with a dot for each level and a larger one where it is set. A press anywhere in a level's
 * share of the track sets it, so there is no small target to hit. */
function EffortBar({ effort }: { effort: Effort }) {
  const { colors, scale } = useLook()
  const at = Math.max(0, effort.levels.findIndex(level => level.id === effort.value))
  const label = effort.levels[at]?.label ?? ''
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
      <div style={{ height: 1, flexShrink: 0, backgroundColor: colors.hairline }} />
      <div style={{ display: 'flex', flexDirection: 'column', gap: 8 * scale, padding: 14, paddingTop: 12 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center' }}>
          <text style={{ color: colors.inkMuted, fontSize: 13 * scale, flexGrow: 1 }}>Effort</text>
          <text testId="effort-label" style={{ color: colors.ink, fontSize: 13 * scale, fontWeight: 500 }}>{label}</text>
        </div>
        <div role="radiogroup" aria-label="Effort" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', height: 34 * scale, borderRadius: 17 * scale, backgroundColor: colors.recess, paddingLeft: 4, paddingRight: 4 }}>
          {effort.levels.map((level, index) => (
            <Button
              key={level.id}
              testId={`effort-${level.id}`}
              aria-label={`Effort ${level.label}`}
              aria-selected={index === at}
              onClick={() => effort.onChange(level.id)}
              style={{ display: 'flex', flexGrow: 1, flexBasis: 0, alignItems: 'center', justifyContent: 'center', height: '100%', cursor: 'pointer', borderRadius: 17 * scale, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
            >
              <div style={index === at
                ? { width: 24 * scale, height: 24 * scale, borderRadius: 12 * scale, backgroundColor: colors.accentText, pointerEvents: 'none' }
                : { width: 6 * scale, height: 6 * scale, borderRadius: 3 * scale, backgroundColor: index < at ? colors.accentText : colors.inkSubtle, pointerEvents: 'none' }} />
            </Button>
          ))}
        </div>
      </div>
    </div>
  )
}

export function ModelPanel({ seats, chosen, onPick, effort, onEscape, footer, empty = 'No models found.' }: {
  seats: Seat[]
  chosen: Chosen | null
  /** `sub`: for a coding agent, one of its own models; left out for the agent on its default. */
  onPick: (seat: string, model: string, sub?: string) => void
  /** Leave out where effort does not apply, and the bar is not drawn. */
  effort?: Effort
  onEscape?: () => void
  /** Under the list, above the effort bar: a way to Settings, say. */
  footer?: ReactNode
  empty?: string
}) {
  const { colors, scale, font } = useLook()
  const renderer = useGpuixRequired()
  const search = useRef<PublicInstance>(null)
  const [wanted, setWanted] = useState('')
  const [at, setAt] = useState(0)
  /** The row whose own models show beside it: `seat/model`. */
  const [beside, setBeside] = useState<string | null>(null)
  const [seatId, setSeatId] = useState(() => (seats.some(seat => seat.id === chosen?.seat) ? chosen!.seat : seats[0]?.id ?? ''))
  useEffect(() => void (search.current && renderer.focusElement?.(search.current.id)), [renderer])
  const seat = seats.find(one => one.id === seatId) ?? seats[0]
  const query = wanted.trim().toLowerCase()
  // Nothing typed: the seat in view. Typing looks everywhere, so a model is found without knowing whose it is.
  const rows = useMemo(() => {
    if (query === '') return (seat?.models ?? []).map(model => ({ seat: seat!.id, model }))
    return seats.flatMap(one => one.models
      .filter(model => `${model.name} ${one.name} ${model.id}`.toLowerCase().includes(query))
      .map(model => ({ seat: one.id, model })))
  }, [seats, seat, query])
  // A name that more than one row carries shows its id too, so two rows never read alike.
  const repeated = useMemo(() => {
    const seen = new Map<string, number>()
    for (const entry of rows) seen.set(entry.model.name, (seen.get(entry.model.name) ?? 0) + 1)
    return new Set([...seen].filter(([, count]) => count > 1).map(([name]) => name))
  }, [rows])
  const marked = Math.min(at, Math.max(rows.length - 1, 0))
  const take = (row?: { seat: string; model: PanelModel }) => {
    if (!row) return
    if (row.model.children?.length) setBeside(beside === `${row.seat}/${row.model.id}` ? null : `${row.seat}/${row.model.id}`)
    else onPick(row.seat, row.model.id)
  }
  const row = ROW * scale
  const show = (id: string) => {
    setSeatId(id)
    setWanted('')
    setAt(0)
    setBeside(null)
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'row' }}>
      <div testId="seat-rail" role="tablist" aria-label="Providers and agents" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 6, width: RAIL, flexShrink: 0, paddingTop: 12, paddingBottom: 12, paddingRight: 4 }}>
        {seats.map(one => <Tile key={one.id} seat={one} here={one.id === seat?.id && query === ''} onPress={show} />)}
      </div>
      <div style={{ display: 'flex', width: 1, flexShrink: 0, backgroundColor: colors.hairline }} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 34 * scale, margin: 6, marginBottom: 2, paddingLeft: 10, paddingRight: 10, borderRadius: radius.control, backgroundColor: colors.recess }}>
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
                setBeside(null)
              }}
              onSubmit={() => take(rows[marked])}
              onKeyDown={event => {
                if (event.key === 'down') setAt(Math.min(marked + 1, rows.length - 1))
                else if (event.key === 'up') setAt(Math.max(marked - 1, 0))
                else if (event.key === 'right' && rows[marked]?.model.children?.length) setBeside(`${rows[marked]!.seat}/${rows[marked]!.model.id}`)
                else if (event.key === 'left' && beside) setBeside(null)
                else if (event.key === 'escape') onEscape?.()
              }}
              theme={{ caret: colors.accentText }}
              style={{ color: colors.ink, fontFamily: font, fontSize: 14 * scale, lineHeight: 20 * scale }}
            />
          </div>
        </div>
        {rows.length > 0 && (
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', paddingLeft: 14, paddingRight: 14, paddingTop: 6, paddingBottom: 2 }}>
            <text testId="model-heading" style={{ color: colors.inkMuted, fontSize: 12 * scale, fontWeight: 500, flexGrow: 1 }}>{query === '' ? (seat?.name ?? '') : 'All matches'}</text>
            <text style={{ color: colors.inkSubtle, fontSize: 12 * scale }}>{String(rows.length)}</text>
          </div>
        )}
        {rows.length === 0 ? (
          <div style={{ display: 'flex', padding: 12 }}>
            <text style={{ color: colors.ink, fontSize: 14 * scale }}>{empty}</text>
          </div>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', width: '100%' }}>
          <virtual-list key={`${seat?.id}:${query}`} estimatedItemHeight={row} style={{ width: '100%', height: Math.min(LIST_MAX * scale, rows.length * row + 8), scrollbarColor: colors.hairlineStrong }}>
            {rows.map((entry, index) => (
              <div key={`${entry.seat}-${entry.model.id}`} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 4, paddingRight: 4, paddingTop: index === 0 ? 4 : 0, paddingBottom: index === rows.length - 1 ? 4 : 0 }}>
                {beside === `${entry.seat}/${entry.model.id}` && entry.model.children?.length ? <Beside seat={seats.find(one => one.id === entry.seat)!} parent={entry.model} onPick={onPick} /> : null}
                <Row seat={entry.seat} model={entry.model} current={entry.seat === chosen?.seat && entry.model.id === chosen.model} marked={index === marked} lit={query !== ''} same={repeated.has(entry.model.name)} open={beside === `${entry.seat}/${entry.model.id}`} onPick={onPick} onOpen={setBeside} />
              </div>
            ))}
          </virtual-list>
          </div>
        )}
        {footer}
        {effort && <EffortBar effort={effort} />}
      </div>
    </div>
  )
}

/** One seat per provider that has models, in the order they were listed: what the rail is built from. */
export function seatsFrom(models: { provider: string; id: string; name: string; agentModels?: { id: string; name: string }[] }[]): Seat[] {
  const seats = new Map<string, Seat>()
  for (const model of models) {
    // Coding agents arrive under the provider `harness`; their seat says what they are.
    const seat = seats.get(model.provider) ?? { id: model.provider, name: model.provider === 'harness' ? 'Coding agents' : model.provider, kind: 'api' as const, models: [] }
    seat.models.push({ id: model.id, name: model.name, ...(model.agentModels?.length ? { children: model.agentModels } : {}) })
    seats.set(model.provider, seat)
  }
  return [...seats.values()]
}
