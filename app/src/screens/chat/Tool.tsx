// One tool call: a row saying what ran, on what and how it went; pressed, it shows what came back in a view made for
// that tool. A call that failed starts open.
import { memo } from 'react'
import { Button } from '@gpuix/react'
import type { ToolItem, ToolSymbol } from '../../bridge'
import { Icon, type IconName } from '../../ui/icon'
import { Spinner } from '../../ui/spinner'
import { Clipped, Text } from '../../ui/text'
import { radius, SECONDARY, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'
import { ToolView } from './ToolView'

const ICONS: Record<ToolSymbol, IconName> = {
  bot: 'bot', dashboard: 'dashboard', file: 'page', file_text: 'file', folder_open: 'folderOpen', github: 'git',
  network: 'network', replace: 'replace', search: 'search', terminal: 'terminal', warning: 'warning',
}

/** A row, flat on the page: what ran, on what, how it went in a word of colour. `bare` is a row inside a cluster, which
 * draws a rail beside its rows, so it sits a little tighter. */
export const Tool = memo(function Tool({ tool, flipped, store, bare }: { tool: ToolItem; flipped: boolean; store: ThreadStore; bare?: boolean }) {
  const { colors, scale } = useLook()
  const open = flipped !== tool.is_error
  const running = tool.output === null
  const { symbol, verb, target, chip } = tool.header
  const state = running ? 'Running…' : chip?.[0]
  const tone = running || !chip || chip[1] === 'plain' ? colors.inkSubtle : chip[1] === 'good' ? colors.success : colors.danger
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, gap: 2 }}>
      <Button
        testId={`tool-${tool.id}`}
        aria-label={[verb, target, state].filter(Boolean).join(' ')}
        aria-expanded={open}
        onClick={() => store.unfold(`tool-${tool.id}`)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 6, paddingRight: 8, paddingTop: bare ? 4 : 6, paddingBottom: bare ? 4 : 6, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface1 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 16, height: 16, flexShrink: 0 }}>
          {running ? (
            <div testId={`tool-running-${tool.id}`} style={{ display: 'flex', flexShrink: 0 }}>
              <Spinner color={colors.accentText} size={14} />
            </div>
          ) : (
            <Icon name={ICONS[symbol]} color={colors.inkSubtle} size={14} />
          )}
        </div>
        <Text tone="muted">{verb}</Text>
        <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
          <Clipped size="xs" mono>{target}</Clipped>
        </div>
        {state && <text style={{ color: tone, fontFamily: SECONDARY, fontSize: 11 * scale, fontWeight: 600, whiteSpace: 'nowrap', flexShrink: 0 }}>{state}</text>}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkSubtle} size={12} />
      </Button>
      {open && tool.body && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 30, paddingBottom: 4 }}>
          <ToolView id={tool.id} body={tool.body} output={tool.output ?? ''} />
        </div>
      )}
    </div>
  )
})
