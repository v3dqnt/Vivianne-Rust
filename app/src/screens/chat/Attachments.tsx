// The files that go with the next message, each with a way to take it off.
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

const nameOf = (path: string) => path.split(/[\\/]/).pop() || path

export function Attachments({ paths, onRemove }: { paths: string[]; onRemove: (path: string) => void }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
      {paths.map(path => (
        <div key={path} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, paddingLeft: 8, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
          <Text size="xs">{nameOf(path)}</Text>
          <IconButton testId={`detach-${path}`} icon="close" label={`Remove ${nameOf(path)}`} onPress={() => onRemove(path)} />
        </div>
      ))}
    </div>
  )
}
