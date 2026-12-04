// One tool call: a row saying what ran, on what and how it went; pressed, it shows what came back in a view made for
// that tool. A call that failed starts open.
import { Button } from '@gpuix/react'
import type { ToolItem, ToolSymbol } from '../../bridge'
import { Icon, type IconName } from '../../ui/icon'
import { Spinner } from '../../ui/spinner'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { ThreadStore } from './store'
import { ToolView } from './ToolView'

const ICONS: Record<ToolSymbol, IconName> = {
  bot: 'bot', dashboard: 'dashboard', file: 'page', file_text: 'file', folder_open: 'folderOpen', github: 'git',
  network: 'network', replace: 'replace', search: 'search', terminal: 'terminal', warning: 'warning',
}

export function Tool({ tool, flipped, store }: { tool: ToolItem; flipped: boolean; store: ThreadStore }) {
  const { colors, scale } = useLook()
  const open = flipped !== tool.is_error
  const running = tool.output === null
  const { symbol, verb, target, chip } = tool.header
  const state = running ? 'Running…' : chip?.[0]
  const tone = running || !chip || chip[1] === 'plain' ? colors.inkMuted : chip[1] === 'good' ? colors.success : colors.danger
  return (
    <div style={{ display: 'flex', flexDirection: 'column', borderRadius: radius.surface, borderWidth: 1, borderColor: colors.hairline, backgroundColor: colors.surface1 }}>
      <Button
        testId={`tool-${tool.id}`}
        aria-label={[verb, target, state].filter(Boolean).join(' ')}
        aria-expanded={open}
        onClick={() => store.unfold(`tool-${tool.id}`)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, paddingLeft: 10, paddingRight: 10, paddingTop: 7, paddingBottom: 7, borderRadius: radius.surface, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
      >
        {running ? (
          <div testId={`tool-running-${tool.id}`} style={{ display: 'flex', flexShrink: 0 }}>
            <Spinner color={colors.accentText} size={16} />
          </div>
        ) : (
          <Icon name={ICONS[symbol]} color={colors.inkMuted} size={16} />
        )}
        <Text tone="muted">{verb}</Text>
        <div style={{ display: 'flex', minWidth: 0 }}>
          <Clipped size="xs" mono>{target}</Clipped>
        </div>
        {state && (
          <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, paddingTop: 1, paddingBottom: 1, borderRadius: 999, backgroundColor: colors.surface3 }}>
            <text style={{ color: tone, fontSize: 11 * scale, whiteSpace: 'nowrap' }}>{state}</text>
          </div>
        )}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkMuted} size={12} />
      </Button>
      {open && tool.body && (
        <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 10, paddingRight: 10, paddingBottom: 10 }}>
          <ToolView id={tool.id} body={tool.body} output={tool.output ?? ''} />
        </div>
      )}
    </div>
  )
}
