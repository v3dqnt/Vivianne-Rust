// Step four: the Reviews and Issues pages, drawn small, with one region lit at a time and a note beside it. The drawing
// is the point: it says where things are without needing a project, a repository or a connection.
import { useState } from 'react'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { PAGES, SKETCH } from './tour'

export function TourStep() {
  const { colors } = useLook()
  const [page, setPage] = useState(0)
  const [at, setAt] = useState(0)
  const current = PAGES[page]!
  const region = current.regions[at]!
  const last = page === PAGES.length - 1 && at === current.regions.length - 1
  const forward = () => {
    if (at < current.regions.length - 1) setAt(at + 1)
    else if (page < PAGES.length - 1) {
      setPage(page + 1)
      setAt(0)
    }
  }
  const pick = (index: number) => {
    setPage(index)
    setAt(0)
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
        {PAGES.map((entry, index) => (
          <PressButton key={entry.id} testId={`tour-${entry.id}`} kind="quiet" selected={index === page} onPress={() => pick(index)}>{entry.label}</PressButton>
        ))}
      </div>
      <div testId="sketch" style={{ display: 'flex', position: 'relative', width: SKETCH.width, height: SKETCH.height, borderRadius: radius.control, backgroundColor: colors.surface2, overflow: 'hidden' }}>
        {/* The title strip of the page. */}
        <div style={{ display: 'flex', position: 'absolute', left: 12, top: 12, width: 90, height: 8, borderRadius: 4, backgroundColor: colors.hairlineStrong }} />
        {current.regions.map((entry, index) => {
          const lit = index === at
          return (
            <div
              key={entry.id}
              testId={`region-${entry.id}`}
              style={{ display: 'flex', position: 'absolute', ...entry.at, borderRadius: 8, backgroundColor: colors.surface1, outlineWidth: lit ? 2 : 0, outlineColor: colors.accentText, opacity: lit ? 1 : 0.6 }}
            >
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10, flexGrow: 1 }}>
                {[0.8, 0.6, 0.7, 0.4].map((share, line) => (
                  <div key={line} style={{ display: 'flex', height: 6, width: `${share * 100}%`, borderRadius: 3, backgroundColor: colors.hairline }} />
                ))}
              </div>
              <div style={{ display: 'flex', position: 'absolute', left: -6, top: -6, width: 18, height: 18, borderRadius: 9, alignItems: 'center', justifyContent: 'center', backgroundColor: lit ? colors.accentText : colors.surface3 }}>
                <text style={{ fontSize: 11, color: lit ? colors.onPrimary : colors.inkMuted }}>{String(index + 1)}</text>
              </div>
            </div>
          )
        })}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
          <Text testId="region-title" weight={500}>{`${at + 1}. ${region.title}`}</Text>
          <Text testId="region-note" tone="muted">{region.note}</Text>
        </div>
        {!last && <PressButton testId="tour-next" onPress={forward}>Next</PressButton>}
      </div>
    </div>
  )
}
