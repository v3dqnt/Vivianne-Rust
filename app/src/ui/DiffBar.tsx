// The bar over a list of changed files, whichever page shows it: a filter over the paths, how many files are viewed,
// the way to the next and previous file, and the choice of one column or two (kept for every diff). Its left edge is the
// page's 16, so it lines up with the words under it.
import { IconButton, PressButton } from './button'
import { Checkbox } from './controls'
import { Field } from './field'
import { Text } from './text'

export function DiffBar({ filter, onFilter, focus, position, viewed, onPrevious, onNext, split, onSplit, tick }: {
  filter?: string
  onFilter?: (value: string) => void
  focus?: { current: (() => void) | null }
  /** `2 of 5`: where the file shown is in the list. */
  position?: string
  /** `4 of 11 viewed`. */
  viewed?: string
  onPrevious?: () => void
  onNext?: () => void
  split?: boolean
  onSplit?: () => void
  /** The shown file's own tick. */
  tick?: { on: boolean; onToggle: () => void }
}) {
  return (
    <div testId="diff-bar" style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexShrink: 0, width: '100%', gap: 6, paddingLeft: 16, paddingRight: 12, paddingBottom: 8 }}>
      {onFilter && (
        <div style={{ display: 'flex', flexDirection: 'column', width: 220, flexShrink: 0 }}>
          <Field testId="file-filter" label="Filter files" placeholder="Filter files  ( / )" value={filter ?? ''} onChange={onFilter} focus={focus} />
        </div>
      )}
      {viewed && <Text testId="viewed-count" size="xs" tone="muted">{viewed}</Text>}
      <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }} />
      {position && <Text size="xs" tone="subtle">{position}</Text>}
      {onPrevious && <PressButton testId="file-previous" kind="quiet" label="Previous file" onPress={onPrevious}>Previous</PressButton>}
      {onNext && <PressButton testId="file-next" kind="quiet" label="Next file" onPress={onNext}>Next</PressButton>}
      {tick && <Checkbox testId="file-viewed" on={tick.on} text="Viewed" label={tick.on ? 'Take the viewed mark off this file' : 'Mark this file viewed'} onChange={tick.onToggle} />}
      {onSplit && <IconButton testId="split-toggle" icon="panel" label={split ? 'Show one column' : 'Show side by side'} selected={split} box={28} glyph={15} onPress={onSplit} />}
    </div>
  )
}
