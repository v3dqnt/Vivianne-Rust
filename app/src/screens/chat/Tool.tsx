// One tool call: a row saying what ran, on what and how it went; pressed, it shows what came back in a view made for
// that tool. A call that failed starts open.
import { Button } from '@gpuix/react'
import type { ToolItem, ToolSymbol } from '../../bridge'
import { Icon, type IconName } from '../../ui/icon'
import { Spinner } from '../../ui/spinner'
import { Clipped, Text } from '../../ui/text'
import { paper, raised } from '../../ui/raised'
import { radius, SECONDARY, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'
import { ToolView } from './ToolView'

const ICONS: Record<ToolSymbol, IconName> = {
  bot: 'bot', dashboard: 'dashboard', file: 'page', file_text: 'file', folder_open: 'folderOpen', github: 'git',
  network: 'network', replace: 'replace', search: 'search', terminal: 'terminal', warning: 'warning',
}

/** `bare` is a row inside a cluster, which is the card: it has none of its own. */
export function Tool({ tool, flipped, store, bare }: { tool: ToolItem; flipped: boolean; store: ThreadStore; bare?: boolean }) {
  const look = useLook()
  const { colors, scale, dark } = look
  const open = flipped !== tool.is_error
  const running = tool.output === null
  const { symbol, verb, target, chip } = tool.header
  const state = running ? 'Running…' : chip?.[0]
  const tone = running || !chip || chip[1] === 'plain' ? colors.inkMuted : chip[1] === 'good' ? colors.success : colors.danger
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...(bare ? {} : { borderRadius: radius.surface + 2, backgroundColor: paper(look), boxShadow: raised(dark) }) }}>
      <Button
        testId={`tool-${tool.id}`}
        aria-label={[verb, target, state].filter(Boolean).join(' ')}
        aria-expanded={open}
        onClick={() => store.unfold(`tool-${tool.id}`)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: bare ? 8 : 10, paddingLeft: bare ? 6 : 8, paddingRight: 12, paddingTop: bare ? 5 : 8, paddingBottom: bare ? 5 : 8, borderRadius: bare ? radius.control : radius.surface + 2, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        {/* What ran, set into its own small well. */}
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: bare ? 20 : 28, height: bare ? 20 : 28, flexShrink: 0, borderRadius: radius.control, ...(bare ? {} : { backgroundColor: colors.recess }) }}>
          {running ? (
            <div testId={`tool-running-${tool.id}`} style={{ display: 'flex', flexShrink: 0 }}>
              <Spinner color={colors.accentText} size={15} />
            </div>
          ) : (
            <Icon name={ICONS[symbol]} color={colors.inkMuted} size={15} />
          )}
        </div>
        <Text tone="muted">{verb}</Text>
        <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
          <Clipped size="xs" mono>{target}</Clipped>
        </div>
        {state && (
          <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, paddingTop: 1, paddingBottom: 1, borderRadius: 999, backgroundColor: colors.surface3 }}>
            <text style={{ color: tone, fontFamily: SECONDARY, fontSize: 11 * scale, fontWeight: 600, whiteSpace: 'nowrap' }}>{state}</text>
          </div>
        )}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkMuted} size={12} />
      </Button>
      {open && tool.body && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: bare ? 6 : 10, paddingRight: bare ? 6 : 10, paddingTop: bare ? 2 : 0, paddingBottom: bare ? 6 : 10 }}>
          <ToolView id={tool.id} body={tool.body} output={tool.output ?? ''} />
        </div>
      )}
    </div>
  )
}
