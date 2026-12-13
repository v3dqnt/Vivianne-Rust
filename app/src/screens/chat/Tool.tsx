// One tool call: a row saying what ran, on what and how it went; pressed, it shows what came back in a view made for
// that tool. A call that failed starts open.
import { memo } from 'react'
import { Button, motion } from '@gpuix/react'
import type { ToolItem } from '../../bridge'
import { Icon } from '../../ui/icon'
import { markOf } from './kinds'
import { Spinner } from '../../ui/spinner'
import { Clipped, Text, Tip, useTip } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import type { ThreadStore } from './store'
import { ToolView } from './ToolView'
import { MadeMedia } from './Media'

/** The mark's tile, its gap to the words, and so where the words (and everything under them) start. */
const TILE = 24
const GAP = 10
const SIDE = 6
export const INDENT = SIDE + TILE + GAP

/** What a call was on. A path reads as its folder, quiet, and its file, in full: the folder gives way first. */
function Target({ text }: { text: string }) {
  const tip = useTip()
  const cut = /\s/.test(text) ? -1 : Math.max(text.lastIndexOf('/'), text.lastIndexOf('\\'))
  const dir = cut > 0 && cut < text.length - 1 ? text.slice(0, cut + 1) : ''
  const name = dir ? text.slice(cut + 1) : text
  return (
    <div {...tip.on} style={{ display: 'flex', flexDirection: 'row', minWidth: 0, flexShrink: 1, flexBasis: 0, flexGrow: 1, overflow: 'hidden' }}>
      {dir && (
        <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
          <Text size="xs" tone="subtle" mono oneLine>{dir}</Text>
        </div>
      )}
      <div style={{ display: 'flex', minWidth: 0, flexShrink: dir ? 0 : 1 }}>
        <Text size="xs" mono oneLine>{name}</Text>
      </div>
      {tip.side && <Tip testId="whole" side={tip.side}>{text}</Tip>}
    </div>
  )
}

/** A row, flat on the page: a mark for the kind of call, what ran, on what, how it went in a word of colour. `bare` is a
 * row inside a cluster, which draws a rail beside its rows, so it sits a little tighter. */
export const Tool = memo(function Tool({ tool, flipped, store, bare }: { tool: ToolItem; flipped: boolean; store: ThreadStore; bare?: boolean }) {
  const { colors, scale, reducedMotion } = useLook()
  const open = flipped !== tool.is_error
  const running = tool.output === null
  const { symbol, verb, target, chip } = tool.header
  const mark = markOf(tool.name, symbol)
  // A call can run fine and still report a failure (a command that exits 1): the badge follows what the chip says.
  const failed = !running && (tool.is_error || chip?.[1] === 'bad')
  const badge = failed ? 'Failed' : 'Completed'
  // The badge already says how it went: the chip's word is shown only when it adds something (`2 lines`).
  const state = running ? 'Running…' : chip?.[0] === badge || chip?.[0] === 'Failed' ? undefined : chip?.[0]
  // Why the agent made the call, in its own few words: shown under the row, where the eye goes next.
  const given = (tool.args as { why?: unknown } | null | undefined)?.why
  const why = typeof given === 'string' ? given.trim() : ''
  const tone = running || !chip || chip[1] === 'plain' ? colors.inkSubtle : chip[1] === 'good' ? colors.success : colors.danger
  return (
    <motion.div animate={{ borderRadius: open ? 14 : 22 }} transition={{ duration: reducedMotion ? 0 : 0.3, ease: [0.23, 1, 0.32, 1] }} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, gap: 2, backgroundColor: colors.surface1, overflow: 'hidden' }}>
      <Button
        testId={`tool-${tool.id}`}
        aria-label={[verb, target, state ?? (running ? undefined : badge)].filter(Boolean).join(' ')}
        aria-expanded={open}
        onClick={() => store.unfold(`tool-${tool.id}`)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: GAP, paddingLeft: 8, paddingRight: 12, paddingTop: 8, paddingBottom: 8, borderRadius: open ? 14 : 22, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        <div testId={running ? undefined : `tool-badge-${tool.id}`} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: TILE, height: TILE, flexShrink: 0, borderRadius: TILE / 2, backgroundColor: failed ? `${colors.danger}24` : colors.surface2 }}>
          {running ? (
            <div testId={`tool-running-${tool.id}`} style={{ display: 'flex', flexShrink: 0 }}>
              <Spinner color={colors.accentText} size={14} />
            </div>
          ) : (
            <Icon name={mark.icon} color={failed ? colors.danger : colors.inkMuted} size={14} />
          )}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minWidth: 0 }}>
            <Text tone="subtle">{verb}</Text>
            <Target text={target} />
            {state && <text style={{ color: tone, fontSize: TYPE.label * scale, fontWeight: 400, whiteSpace: 'nowrap', flexShrink: 0 }}>{state}</text>}
          </div>
          {why && (
            <div testId={`tool-why-${tool.id}`} style={{ display: 'flex', minWidth: 0 }}>
              <Clipped size="xs" tone="muted">{why}</Clipped>
            </div>
          )}
        </div>
        {!running && (
          <div testId={`tool-status-${tool.id}`} style={{ display: 'flex', alignItems: 'center', height: 22, paddingLeft: 9, paddingRight: 9, borderRadius: 11, flexShrink: 0, backgroundColor: failed ? `${colors.danger}12` : `${colors.success}1f` }}>
            <text style={{ color: failed ? colors.danger : colors.success, fontSize: TYPE.label * scale, fontWeight: 500, whiteSpace: 'nowrap' }}>{badge}</text>
          </div>
        )}
        <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkSubtle} size={12} />
      </Button>
      {tool.name === 'generate_media' && tool.output && !tool.is_error && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: INDENT }}>
          <MadeMedia output={tool.output} />
        </div>
      )}
      {open && tool.body && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: INDENT, paddingRight: 10, paddingBottom: 8 }}>
          <ToolView id={tool.id} name={tool.name} args={tool.args} body={tool.body} output={tool.output ?? ''} onForget={store.forgetMemory} />
        </div>
      )}
    </motion.div>
  )
})
