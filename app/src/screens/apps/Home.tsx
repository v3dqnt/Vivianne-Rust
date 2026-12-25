// The Apps home: every app the person has met, as tiles or as rows. A press opens an app; a right click, or the dots,
// tells about it.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { AppInfo } from '../../bridge/panels'
import { IconButton, PressButton } from '../../ui/button'
import { Floating } from '../../ui/floating'
import { Appear } from '../../ui/motion'
import { Scroll } from '../../ui/page'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { AppIcon } from './AppIcon'
import { Details, standing } from './Details'

export type Layout = 'tiles' | 'rows'

const TILE = 176

export function Home({ apps, layout, onLayout, onOpen }: { apps: AppInfo[]; layout: Layout; onLayout: (layout: Layout) => void; onOpen: (id: string) => void }) {
  return (
    <Scroll id="apps-home">
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          <Text testId="page-title" size="lg" weight={600}>Apps</Text>
          <Text size="xs" tone="subtle">{apps.length === 1 ? '1 app' : `${apps.length} apps`}</Text>
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
          <PressButton kind="quiet" testId="apps-tiles" selected={layout === 'tiles'} onPress={() => onLayout('tiles')}>Tiles</PressButton>
          <PressButton kind="quiet" testId="apps-rows" selected={layout === 'rows'} onPress={() => onLayout('rows')}>Rows</PressButton>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: layout === 'tiles' ? 'row' : 'column', flexWrap: 'wrap', gap: layout === 'tiles' ? 12 : 6 }}>
        {apps.map((app, at) => (
          <Entry key={app.id} app={app} layout={layout} first={at === 0} onOpen={onOpen} />
        ))}
      </div>
    </Scroll>
  )
}

function Entry({ app, layout, onOpen }: { app: AppInfo; layout: Layout; first: boolean; onOpen: (id: string) => void }) {
  const { colors } = useLook()
  const [told, setTold] = useState(false)
  const tile = layout === 'tiles'
  const tone = app.status === 'approved' ? 'subtle' : app.status === 'pending' ? 'accent' : 'danger'
  const line = app.status === 'approved' ? `v${app.version}` : standing(app)
  return (
    <Appear as="menu" from={8} style={{ width: tile ? TILE : undefined, flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'column', position: 'relative' }}>
        <Button
          testId={`app-tile-${app.id}`}
          aria-label={app.name}
          onClick={event => {
            if (event?.button !== 2) onOpen(app.id)
          }}
          onMouseDown={event => {
            if (event?.button === 2) setTold(open => !open)
          }}
          style={{ display: 'flex', flexDirection: tile ? 'column' : 'row', alignItems: tile ? 'flex-start' : 'center', gap: tile ? 14 : 12, padding: tile ? 16 : 10, paddingRight: tile ? 16 : 40, minHeight: tile ? 118 : undefined, borderRadius: radius.surface, backgroundColor: colors.surface1, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
        >
          <AppIcon name={app.name} icon={app.icon} size={tile ? 44 : 36} />
          <div style={{ display: 'flex', flexDirection: 'column', gap: 1, minWidth: 0, alignItems: 'flex-start' }}>
            <Text weight={600} oneLine>{app.name}</Text>
            <Text size="xs" tone={tone} oneLine>{line}</Text>
          </div>
        </Button>
        <div style={{ position: 'absolute', top: tile ? 8 : 6, right: tile ? 8 : 6 }}>
          <IconButton testId={`app-more-${app.id}`} icon="more" label={`About ${app.name}`} onPress={() => setTold(open => !open)} />
        </div>
        {told && (
          <Floating role="dialog" side="bottom" align="start" width={280} padding={0} gap={2} onEscape={() => setTold(false)} onOutside={() => setTold(false)}>
            <Details app={app}>
              <PressButton kind="primary" testId={`app-open-${app.id}`} onPress={() => (setTold(false), onOpen(app.id))}>Open</PressButton>
            </Details>
          </Floating>
        )}
      </div>
    </Appear>
  )
}
