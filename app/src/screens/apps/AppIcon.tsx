// An app's icon on its tile: the icon its manifest named when the set has it, else the first letter of its name.
import { Icon, iconNamed } from '../../ui/icon'
import { useLook } from '../../ui/theme'

export function AppIcon({ name, icon, size = 40 }: { name: string; icon: string | null; size?: number }) {
  const { colors } = useLook()
  const known = iconNamed(icon)
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: size, height: size, borderRadius: size / 3, backgroundColor: colors.surface3 }}>
      {known ? (
        <Icon name={known} color={colors.accentText} size={Math.round(size * 0.5)} />
      ) : (
        <text style={{ color: colors.accentText, fontSize: Math.round(size * 0.42), fontWeight: 600 }}>{(name.trim()[0] ?? '?').toUpperCase()}</text>
      )}
    </div>
  )
}
