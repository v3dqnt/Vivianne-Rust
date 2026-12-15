// Who is on the project, and who is here now: a dot and a word, so it does not rest on colour alone.
import type { Pairing } from '../../bridge'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

const initial = (name: string) => (name.trim()[0] ?? '?').toUpperCase()
const capital = (name: string) => name.charAt(0).toUpperCase() + name.slice(1)

export function Members({ members }: { members: Pairing['members'] }) {
  const { colors } = useLook()
  const online = members.filter(m => m.presence === 'online').length
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6 }}>
      <Text size="label" tone="subtle" weight={600}>{`Members · ${online} of ${members.length} online`}</Text>
      <div style={{ display: 'flex', flexDirection: 'column', borderRadius: radius.surface, backgroundColor: colors.surface2, paddingTop: 4, paddingBottom: 4 }}>
        {members.map(m => {
          const dot = { online: colors.success, connecting: colors.warning, offline: colors.inkSubtle }[m.presence]
          return (
            <div key={`${m.you}-${m.name}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, paddingLeft: 12, paddingRight: 12, paddingTop: 7, paddingBottom: 7 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28, height: 28, borderRadius: 14, backgroundColor: colors.surface3 }}>
                <Text size="sm" weight={600} tone="muted">{m.you ? 'Y' : initial(m.name)}</Text>
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
                <Text weight={500} oneLine>{m.you ? 'You' : capital(m.name)}</Text>
              </div>
              <div style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: dot }} />
              <Text size="xs" tone="subtle">{m.detail}</Text>
            </div>
          )
        })}
      </div>
    </div>
  )
}
