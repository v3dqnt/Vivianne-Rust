// A box to pick one of a long list by typing part of its name.
import { useState } from 'react'
import { PressButton, Row } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Field } from '../../ui/field'
import { Read } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'

const SHOWN = 60

export function Picker({ title, load, onPick, onClose }: {
  title: string
  load: () => Promise<{ value: string; label: string }[]>
  onPick: (value: string) => void
  onClose: () => void
}) {
  const { colors } = useLook()
  const of = useResource(load)
  const [wanted, setWanted] = useState('')
  return (
    <Box testId="picker" width={520} title={title} onClose={onClose}>
      <Field testId="picker-search" label="Search" value={wanted} placeholder="Search" onChange={setWanted} />
      <div style={{ display: 'flex', flexDirection: 'column', height: 320, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 1 }}>
          <Read of={of}>
            {all => {
              const found = all.filter(one => one.label.toLowerCase().includes(wanted.trim().toLowerCase()))
              return (
                <>
                  {found.length === 0 && <Text tone="subtle">Nothing to pick. Connect a provider first.</Text>}
                  {found.slice(0, SHOWN).map(one => (
                    <Row key={one.value} testId={`pick-${one.value}`} label={one.label} onPress={() => onPick(one.value)}>
                      <Text oneLine>{one.label}</Text>
                    </Row>
                  ))}
                  {found.length > SHOWN && <Text size="xs" tone="subtle">{`${found.length - SHOWN} more: type to narrow the list.`}</Text>}
                </>
              )
            }}
          </Read>
        </div>
      </div>
      <BoxButtons>
        <PressButton testId="picker-close" onPress={onClose}>Cancel</PressButton>
      </BoxButtons>
    </Box>
  )
}
