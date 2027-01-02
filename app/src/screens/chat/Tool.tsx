// One tool call: a row saying what ran, on what and how it went; pressed, it shows what came back in a view made for
// that tool. A call that failed starts open.
import { memo } from 'react'
import { Button } from '@gpuix/react'
import type { ToolItem } from '../../bridge'
import { Icon } from '../../ui/icon'
import { markOf } from './kinds'
import { Spinner } from '../../ui/spinner'
import { Clipped, Text, Tip, useTip } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import type { ThreadStore } from './store'
import { ToolView } from './ToolView'
import { MadeMedia, ReadImage, readImage } from './Media'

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

/** A row, flat on the page: a mark for the kind of call, what ran, on what, and why. Success is the normal case, so it is a
 * quiet tick; only a failure takes colour and a word. An open row gains a surface, so the row and what came back read as one. */
export const Tool = memo(function Tool({ tool, flipped, store }: { tool: ToolItem; flipped: boolean; store: ThreadStore; bare?: boolean }) {
  const { colors, scale } = useLook()
  const open = flipped !== tool.is_error
  const running = tool.output === null
  const { symbol, verb, target, chip } = tool.header
  const mark = markOf(tool.name, symbol)
  // A call can run fine and still report a failure (a command that exits 1): the status follows what the chip says.
  const failed = !running && (tool.is_error || chip?.[1] === 'bad')
  const badge = failed ? 'Failed' : 'Completed'
  // The status already says how it went: the chip's word is shown only when it adds something (`2 lines`, `exit 1`).
  const state = running ? 'Running…' : chip?.[0] === badge || chip?.[0] === 'Failed' ? undefined : chip?.[0]
  // Why the agent made the call, in its own few words: shown under the row, where the eye goes next.
  const given = (tool.args as { why?: unknown } | null | undefined)?.why
  const why = typeof given === 'string' ? given.trim() : ''
  const tone = failed ? colors.danger : running ? colors.accentText : colors.inkSubtle
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, borderRadius: radius.surface, backgroundColor: open ? colors.surface1 : undefined }}>
      <Button
        testId={`tool-${tool.id}`}
        aria-label={[verb, target, state, running ? undefined : badge].filter(Boolean).join(' ')}
        aria-expanded={open}
        onClick={() => store.unfold(`tool-${tool.id}`)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: why ? 'flex-start' : 'center', gap: GAP, paddingLeft: SIDE, paddingRight: 10, paddingTop: 7, paddingBottom: 7, borderRadius: radius.surface, cursor: 'pointer', hover: { backgroundColor: open ? colors.surface2 : colors.surface1 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        <div testId={running ? undefined : `tool-badge-${tool.id}`} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: TILE, height: TILE, flexShrink: 0, borderRadius: 7, backgroundColor: failed ? `${colors.danger}24` : colors.surface2 }}>
          {running ? (
            <div testId={`tool-running-${tool.id}`} style={{ display: 'flex', flexShrink: 0 }}>
              <Spinner color={colors.accentText} size={13} />
            </div>
          ) : (
            <Icon name={mark.icon} color={failed ? colors.danger : colors.inkMuted} size={13} />
          )}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexGrow: 1, flexBasis: 0, minWidth: 0, paddingTop: why ? 1 : 0 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 7, minWidth: 0, height: 22 }}>
            <text style={{ color: colors.inkMuted, fontSize: TYPE.small * scale, whiteSpace: 'nowrap', flexShrink: 0 }}>{verb}</text>
            <Target text={target} />
          </div>
          {why && (
            <div testId={`tool-why-${tool.id}`} style={{ display: 'flex', minWidth: 0 }}>
              <Clipped size="xs" tone="subtle">{why}</Clipped>
            </div>
          )}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 22, marginTop: why ? 1 : 0, flexShrink: 0 }}>
          {state && <text style={{ color: tone, fontSize: TYPE.label * scale, whiteSpace: 'nowrap' }}>{state}</text>}
          {!running && (
            <div testId={`tool-status-${tool.id}`} style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
              {failed ? (
                <text style={{ color: colors.danger, fontSize: TYPE.label * scale, fontWeight: 500, whiteSpace: 'nowrap' }}>Failed</text>
              ) : (
                <Icon name="check" color={colors.inkSubtle} size={13} />
              )}
            </div>
          )}
          <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkSubtle} size={12} />
        </div>
      </Button>
      {/* What a tool made or read, drawn or played where it was returned, whichever tool it was. */}
      {tool.output && !tool.is_error && (tool.name === 'generate_media' || tool.name.startsWith('mcp__')) && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: INDENT }}>
          <MadeMedia output={tool.output} />
        </div>
      )}
      {!tool.is_error && readImage(tool.details) && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: INDENT }}>
          <ReadImage shot={readImage(tool.details)!} />
        </div>
      )}
      {open && tool.body && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: INDENT, paddingRight: 10, paddingBottom: 10 }}>
          <ToolView id={tool.id} name={tool.name} args={tool.args} body={tool.body} output={tool.output ?? ''} onForget={store.forgetMemory} />
        </div>
      )}
    </div>
  )
})
