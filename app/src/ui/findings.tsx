// One finding as it stands under a line of a diff, or in a list: its severity in words and a mark, where it points, what
// it says, and what can be done: send it to Vivianne to fix, or dismiss it. Changes and Reviews use this one.
//
// It is not a card. On the diff it is a `surface-1` band the width of the diff, like a hunk's bar (what sits on the page
// is `surface-1`); elsewhere it is the same block with `sm` corners. The one filled button is the first of its row, so
// its edge lines up with the words above it.
import { PressButton } from './button'
import { Checkbox } from './controls'
import { fingerprint } from './diffFiles'
import { Icon } from './icon'
import { Text } from './text'
import { radius, useLook } from './theme'

export interface Shown {
  severity: string
  location: string
  /** What a model wrote: shown as written. */
  text: string
}

/** A finding's identity, so a dismissal holds across reads of the same review. */
export const findingId = (finding: Shown) => fingerprint(`${finding.severity}\n${finding.location}\n${finding.text}`)

/** The severity as a mark and a word: never the colour alone. */
export function Severity({ severity }: { severity: string }) {
  const { colors } = useLook()
  const high = severity === 'High'
  const medium = severity === 'Medium'
  const color = high ? colors.danger : medium ? colors.warning : colors.inkSubtle
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 5 }}>
      <Icon name={high || medium ? 'warning' : 'info'} color={color} size={14} />
      <Text weight={600} tone={high ? 'danger' : medium ? 'ink' : 'muted'}>{severity}</Text>
    </div>
  )
}

export function FindingCard({ finding, id, onFix, onDismiss, old, tick, ticked, onShow, flush }: {
  /** Goes to where the finding points. */
  onShow?: () => void
  finding: Shown
  /** Makes the buttons' test ids and names. */
  id: string
  onFix?: () => void
  onDismiss?: () => void
  /** The file or commit changed since it was found. */
  old?: boolean
  /** A box to tick it, for sending several. */
  tick?: () => void
  ticked?: boolean
  /** Under a line of a diff: the block runs the whole width, with square corners. */
  flush?: boolean
}) {
  const { colors } = useLook()
  return (
    <div testId={`finding-${id}`} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, paddingLeft: flush ? 16 : 12, paddingRight: 12, paddingTop: 10, paddingBottom: 10, borderRadius: flush ? 0 : radius.row, backgroundColor: colors.surface1, opacity: old ? 0.75 : 1 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, minWidth: 0 }}>
        {tick && <Checkbox testId={`finding-tick-${id}`} on={!!ticked} label={`${ticked ? 'Leave out' : 'Add'} the ${finding.severity} finding at ${finding.location} ${ticked ? 'from' : 'to'} the ones to fix`} onChange={tick} />}
        <Severity severity={finding.severity} />
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
          <Text size="xs" tone="subtle" mono oneLine>{finding.location}</Text>
        </div>
        {old && <Text size="xs" tone="muted">Out of date</Text>}
      </div>
      <Text tone="muted">{finding.text}</Text>
      {(onFix || onDismiss || onShow) && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          {onFix && <PressButton testId={`finding-fix-${id}`} label={`Fix the ${finding.severity} finding at ${finding.location} with Vivianne`} onPress={onFix}>Fix with Vivianne</PressButton>}
          {onShow && <PressButton testId={`finding-show-${id}`} kind="quiet" label={`Show ${finding.location} in the diff`} onPress={onShow}>Show</PressButton>}
          {onDismiss && <PressButton testId={`finding-dismiss-${id}`} kind="quiet" label={`Dismiss the finding at ${finding.location}`} onPress={onDismiss}>Dismiss</PressButton>}
        </div>
      )}
    </div>
  )
}
