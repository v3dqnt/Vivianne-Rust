// A box to pick a model for a job: the app's one model picker (`ui/modelPanel`), without the effort bar, because a job
// being routed to a model has no effort of its own to set.
import { useMemo } from 'react'
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { ModelPanel, seatsFrom } from '../../ui/modelPanel'
import { Read } from '../../ui/page'
import { useResource } from '../../ui/resource'

export interface Pickable {
  provider: string
  id: string
  name: string
}

export function Picker({ title, load, onPick, onClose }: {
  title: string
  load: () => Promise<Pickable[]>
  onPick: (provider: string, id: string) => void
  onClose: () => void
}) {
  const of = useResource(load)
  return (
    <Box testId="picker" width={500} title={title} onClose={onClose}>
      <Read of={of}>{all => <Panel all={all} onPick={onPick} onClose={onClose} />}</Read>
      <BoxButtons>
        <PressButton testId="picker-close" onPress={onClose}>Cancel</PressButton>
      </BoxButtons>
    </Box>
  )
}

function Panel({ all, onPick, onClose }: { all: Pickable[]; onPick: (provider: string, id: string) => void; onClose: () => void }) {
  const seats = useMemo(() => seatsFrom(all), [all])
  return <ModelPanel seats={seats} chosen={null} onPick={onPick} onEscape={onClose} empty="Nothing to pick. Connect a provider first." />
}
