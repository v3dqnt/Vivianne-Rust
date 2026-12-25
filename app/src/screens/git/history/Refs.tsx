// The branches and tags on a commit.
import { Button } from '@gpuix/react'
import type { GitRef } from '../../../bridge'
import { Icon } from '../../../ui/icon'
import { Text } from '../../../ui/text'
import { radius, useLook } from '../../../ui/theme'
import { readable } from '../../../ui/names'

const SAYS = { head: 'Checked out', branch: 'Branch', remote: 'On a remote', tag: 'Tag' } as const

/** At most `most` of them, then how many more there are. With `onPick` each is a button. */
export function Refs({ refs, most = refs.length, widest = 180, onPick }: { refs: GitRef[]; most?: number; widest?: number; onPick?: (ref: GitRef) => void }) {
  const { colors, scale } = useLook()
  const shown = refs.slice(0, most)
  return (
    <>
      {shown.map(ref => {
        const inside = (
          <>
            <Icon name={ref.kind === 'head' ? 'check' : ref.kind === 'remote' ? 'network' : ref.kind === 'tag' ? 'tag' : 'branch'} size={11 * scale} color={ref.kind === 'head' ? colors.accentText : colors.inkSubtle} />
            <Text size="xs" tone={ref.kind === 'head' ? 'ink' : 'muted'} oneLine>{readable(ref.name)}</Text>
          </>
        )
        const key = `${ref.kind} ${ref.name}`
        const says = `${SAYS[ref.kind]}: ${ref.name}`
        const style = { display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, flexShrink: 0, maxWidth: widest * scale, height: 20 * scale, paddingLeft: 6, paddingRight: 6, borderRadius: radius.row, backgroundColor: ref.kind === 'head' ? colors.surface3 : colors.surface2 } as const
        if (!onPick) return <div key={key} aria-label={says} style={style}>{inside}</div>
        return (
          <Button key={key} testId={`ref-${ref.name}`} aria-label={`Show the commits of ${ref.name}`} onClick={() => onPick(ref)} style={{ ...style, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}>
            {inside}
          </Button>
        )
      })}
      {refs.length > most && <Text size="xs" tone="subtle">{`+${refs.length - most}`}</Text>}
    </>
  )
}
