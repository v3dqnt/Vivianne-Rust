// The one shape of a project's page, used three ways: as it is published, while a draft is edited, and as the form
// for a new project (the same page with empty slots). Flat surfaces a step apart, hairlines, one accent (DESIGN.md).
import type { ReactNode } from 'react'
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { ProjectChip } from '../../bridge'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Chips, Tile, hueOf } from './Market'

const COVER = 112
const ICON = 76
const SIDE = 300
const SHOT_RATIO = 10 / 16

/** The project's own colour behind the hero: flat, never a gradient. */
export const coverOf = (seed: string) => `hsl(${hueOf(seed)}, 26%, 19%)`

/** The icon: the picture when there is one, else the lettered tile. */
export function Icon({ url, name, seed, size = ICON }: { url?: string | null; name: string; seed: string; size?: number }) {
  const { scale, colors } = useLook()
  const side = size * scale
  if (url) return <img testId="project-icon" src={url} objectFit="cover" style={{ width: side, height: side, flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.recess }} />
  return <Tile name={name || '?'} seed={seed} size={size} />
}

/** The top of the page: a band of the project's colour, its icon sitting on the band's edge, then the name, the one-line
 * summary and the facts, with what you can do on the right. Each part is a node, so editing can put a field there. */
export function Hero({ seed, icon, title, summary, chips, actions, back }: {
  seed: string
  icon: ReactNode
  title: ReactNode
  summary: ReactNode
  chips?: ProjectChip[]
  actions?: ReactNode
  back?: ReactNode
}) {
  const { scale, colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', height: COVER * scale, padding: 10, borderTopLeftRadius: radius.surface, borderTopRightRadius: radius.surface, backgroundColor: coverOf(seed) }}>
        {back}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', gap: 18, paddingLeft: 24, paddingRight: 24, marginTop: -(ICON / 2) * scale }}>
        <div style={{ display: 'flex', flexShrink: 0, padding: 4, borderRadius: radius.surface + 4, backgroundColor: colors.surface1 }}>{icon}</div>
        <div style={{ flexGrow: 1 }} />
        {actions && <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, paddingBottom: 4 }}>{actions}</div>}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 8, paddingLeft: 24, paddingRight: 24, paddingTop: 14, paddingBottom: 22 }}>
        {title}
        {summary}
        {chips && chips.length > 0 && <Chips chips={chips} />}
      </div>
    </div>
  )
}

/** The page's name, as published. */
export function Title({ children }: { children: string }) {
  return <Text testId="project-name" size="title" weight={600}>{children}</Text>
}

/** The main column and the facts beside it. */
export function Columns({ main, side }: { main: ReactNode; side: ReactNode }) {
  const { scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', gap: 16, flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16, flexGrow: 1, flexBasis: 0, minWidth: 0 }}>{main}</div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16, width: SIDE * scale, flexShrink: 0 }}>{side}</div>
    </div>
  )
}

/** A surface with a small sentence-case label, and an optional action at the label's end. */
export function Panel({ label, action, children, testId }: { label?: string; action?: ReactNode; children: ReactNode; testId?: string }) {
  const { colors } = useLook()
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', gap: 12, padding: 18, flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      {(label || action) && (
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minHeight: 24 }}>
          {label && <Text size="label" weight={500} tone="subtle">{label}</Text>}
          <div style={{ flexGrow: 1 }} />
          {action}
        </div>
      )}
      {children}
    </div>
  )
}

/** One fact in the side column: what it is, then its value, which may be pressed. */
export function Fact({ label, value, onPress, testId }: { label: string; value: string; onPress?: () => void; testId?: string }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, minHeight: 22 }}>
      <div style={{ width: 92, flexShrink: 0 }}><Text size="sm" tone="subtle">{label}</Text></div>
      {onPress ? (
        <Button testId={testId} aria-label={`${label}: ${value}`} onClick={onPress} style={{ display: 'flex', minWidth: 0, cursor: 'pointer', hover: { opacity: 0.8 } }}>
          <text style={{ color: colors.accentText, fontSize: 13 }}>{value}</text>
        </Button>
      ) : (
        <Text size="sm" oneLine>{value}</Text>
      )}
    </div>
  )
}

/** An empty place that something will fill: a recessed area with what to add. Pressing it adds that. */
export function Slot({ label, hint, onPress, height, width, testId }: { label: string; hint?: string; onPress?: () => void; height: number; width?: number; testId: string }) {
  const { scale, colors } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={label}
      onClick={onPress}
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 4,
        height: height * scale,
        ...(width ? { width: width * scale, flexShrink: 0 } : { flexGrow: 1 }),
        padding: 8,
        borderRadius: radius.surface,
        backgroundColor: colors.recess,
        borderWidth: 1,
        borderStyle: 'dashed',
        borderColor: colors.hairlineStrong,
        cursor: onPress ? 'pointer' : 'default',
        hover: onPress ? { backgroundColor: colors.surface2 } : {},
      }}
    >
      <Text size="sm" tone="muted">{label}</Text>
      {hint && <Text size="label" tone="subtle">{hint}</Text>}
    </Button>
  )
}

/** A line standing in for text not written yet. */
export function Placeholder({ width = '60%', height = 12 }: { width?: string | number; height?: number }) {
  const { colors } = useLook()
  return <div style={{ width, height, borderRadius: 4, backgroundColor: colors.surface2, flexShrink: 0 }} />
}

export interface Shot {
  id: string
  url: string
  caption: string
}

/** Screenshots: the chosen one large, the rest as a strip beneath to pick from. `remove` puts a button on each. */
export function Gallery({ shots, remove, add }: { shots: Shot[]; remove?: (id: string) => void; add?: ReactNode }) {
  const { scale, colors } = useLook()
  const [picked, setPicked] = useState(0)
  const at = Math.min(picked, Math.max(0, shots.length - 1))
  const shown = shots[at]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
      {shown && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <img testId={`shot-${shown.id}`} src={shown.url} objectFit="cover" style={{ width: '100%', aspectRatio: 1 / SHOT_RATIO, borderRadius: radius.control, backgroundColor: colors.recess }} />
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minHeight: 22 }}>
            <div style={{ flexGrow: 1, minWidth: 0 }}>{shown.caption && <Text size="sm" tone="muted">{shown.caption}</Text>}</div>
            {remove && (
              <Button testId={`remove-${shown.id}`} aria-label="Remove this screenshot" onClick={() => remove(shown.id)} style={{ cursor: 'pointer', hover: { opacity: 0.8 } }}>
                <text style={{ color: colors.danger, fontSize: 12.5 }}>Remove</text>
              </Button>
            )}
          </div>
        </div>
      )}
      {(shots.length > 1 || add) && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
          {shots.length > 1 &&
            shots.map((shot, index) => (
              <Button key={shot.id} testId={`thumb-${shot.id}`} aria-label={shot.caption || `Screenshot ${index + 1}`} onClick={() => setPicked(index)} style={{ display: 'flex', borderRadius: radius.control, padding: 2, backgroundColor: index === at ? colors.accentText : 'transparent', cursor: 'pointer' }}>
                <img src={shot.url} objectFit="cover" style={{ width: 96 * scale, height: 96 * SHOT_RATIO * scale, borderRadius: radius.control - 2 }} />
              </Button>
            ))}
          {add}
        </div>
      )}
    </div>
  )
}

/** People as faces with their names, each opening their profile. */
export function Faces({ people, open }: { people: { login: string; avatar: string | null; commits: number; profile: string }[]; open: (address: string) => void }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {people.map(person => (
        <Button key={person.login} testId={`contributor-${person.login}`} aria-label={`${person.login} on GitHub`} onClick={() => open(person.profile)} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, padding: 4, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface2 } }}>
          {person.avatar ? <img src={person.avatar} objectFit="cover" style={{ width: 26, height: 26, borderRadius: 13 }} /> : <Tile name={person.login} size={26} />}
          <div style={{ flexGrow: 1, minWidth: 0 }}><Text size="sm" oneLine>{person.login}</Text></div>
          <Text size="label" tone="subtle">{`${person.commits}`}</Text>
        </Button>
      ))}
    </div>
  )
}
