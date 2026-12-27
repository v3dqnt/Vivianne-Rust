// The sidebar folded to a narrow rail: the project's tile, the pages' icons where they stood, and the foot's buttons.
// The threads button opens the project's threads beside the rail, without moving the page.
import { useState } from 'react'
import { DismissableLayer } from '@gpuix/react'
import { IconButton } from '../../ui/button'
import { useOpener } from '../../ui/floating'
import { useOverlay } from '../../ui/overlays'
import { floating } from '../../ui/raised'
import { Spinner } from '../../ui/spinner'
import { Appear } from '../../ui/motion'
import { radius, useLook } from '../../ui/theme'
import { SuperbotMark } from '../../ui/superbotMark'
import { Text } from '../../ui/text'
import { CollapseButton } from './CollapseButton'
import { LISTED, listedAs } from './page'
import { Threads } from './Threads'
import type { PickFolder } from './threadMoves'
import type { Shell } from './useShell'
import { PAGE_ICONS } from './pageIcons'
import { fill } from '../../ui/layout'
import { INSET, RAIL_WIDTH, SIDEBAR_WIDTH } from './width'
import { DragArea, framed } from '../../ui/frame'

export function Rail({ shell, onLeft, onExpand, onSettings, pickFolder }: {
  shell: Shell
  onLeft: boolean
  onExpand: () => void
  onSettings: () => void
  pickFolder: PickFolder
}) {
  const { colors } = useLook()
  const sidebar = shell.sidebar
  const [peek, setPeek] = useState(false)
  const opener = useOpener(peek, setPeek)
  if (!sidebar) return null
  const running = sidebar.open.some(thread => thread.running)
  return (
    <div testId="rail" style={{ display: 'flex', flexDirection: 'column', width: RAIL_WIDTH, height: '100%', flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row', height: INSET, flexShrink: 0 }}>{framed && <DragArea />}</div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minHeight: 0, marginLeft: INSET, marginRight: INSET, marginBottom: INSET, borderRadius: radius.control, backgroundColor: colors.surface1 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', height: 48, flexShrink: 0 }}>
        <div aria-label={sidebar.name} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28, height: 28, borderRadius: radius.row, backgroundColor: colors.surface3 }}>
          <Text weight={600}>{sidebar.name.slice(0, 1).toUpperCase()}</Text>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 1, ...fill, paddingTop: 8, paddingBottom: 8 }}>
        {LISTED.map(listed => (
          <IconButton key={listed.name} testId={`page-${listed.name}`} icon={PAGE_ICONS[listed.name]} label={listed.title} selected={listedAs(shell.page) === listed.name} onPress={() => shell.go({ name: listed.name })} />
        ))}
        <IconButton testId="rail-new" icon="newChat" label="New chat" onPress={shell.newThread} />
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', marginTop: 12 }}>
          <IconButton testId="rail-threads" icon="chatBubble" label="Threads" selected={peek || shell.page.name === 'thread'} onPress={opener.press} />
          {running && <Spinner color={colors.accentText} />}
          {peek && <Peek shell={shell} onLeft={onLeft} pickFolder={pickFolder} onClose={opener.outside} onEscape={() => setPeek(false)} />}
        </div>
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <IconButton testId="page-superbot" icon={<SuperbotMark size={18} />} label="Superbot" selected={shell.page.name === 'superbot'} onPress={() => shell.go({ name: 'superbot' })} />
        <IconButton testId="page-home" icon="explore" label="Explore" selected={shell.page.name === 'home' || shell.page.name === 'explore'} onPress={() => shell.go({ name: 'home' })} />
        <IconButton testId="page-usage" icon="chart" label="Usage" selected={shell.page.name === 'usage'} onPress={() => shell.go({ name: 'usage' })} />
        <IconButton testId="page-settings" icon="settings" label="Settings" onPress={onSettings} />
        <CollapseButton onPress={onExpand} />
      </div>
      </div>
    </div>
  )
}

function Peek({ shell, onLeft, pickFolder, onClose, onEscape }: {
  shell: Shell
  onLeft: boolean
  pickFolder: PickFolder
  onClose: () => void
  onEscape: () => void
}) {
  const { colors, font, dark } = useLook()
  useOverlay()
  return (
    <DismissableLayer onEscapeKeyDown={onEscape}>
    <anchored side={onLeft ? 'right' : 'left'} align="start" gap={8} fit="snap" snapMargin={8} deferred priority={1} occlude style={{ backgroundColor: '#00000000', borderRadius: radius.composer }}>
      <Appear as="menu">
        <div testId="rail-peek" role="dialog" onMouseDownOutside={onClose} style={{ display: 'flex', flexDirection: 'column', width: SIDEBAR_WIDTH, height: 360, padding: 8, borderRadius: radius.composer, borderWidth: 1, borderColor: colors.hairlineStrong, backgroundColor: colors.recess, boxShadow: floating(dark), fontFamily: font }}>
          <div style={{ display: 'flex', paddingLeft: 8, flexShrink: 0 }}>
            <Text size="sm" weight={600} oneLine>{shell.sidebar!.name}</Text>
          </div>
          <Threads sidebar={shell.sidebar!} shell={shell} pickFolder={pickFolder} />
        </div>
      </Appear>
    </anchored>
    </DismissableLayer>
  )
}
