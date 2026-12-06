// A box over the window. The page behind cannot be used until it closes; Escape and a press outside close it.
import type { ReactNode } from 'react'
import { Dialog, DialogBackdrop, DialogPopup, DialogPortal } from '@gpuix/react'
import { PressButton } from './button'
import { Text } from './text'
import { Appear } from './motion'
import { useOverlay } from './overlays'
import { floating } from './raised'
import { radius, useLook } from './theme'

export function Box({ title, onClose, children, width = 440, testId }: {
  title: string
  onClose: () => void
  children: ReactNode
  width?: number
  testId?: string
}) {
  const { colors, font, dark } = useLook()
  useOverlay()
  return (
    <Dialog open onOpenChange={open => !open && onClose()}>
      <DialogPortal>
        <Appear as="box" style={{ position: 'absolute', top: 0, left: 0, width: '100%', height: '100%' }}>
          <DialogBackdrop style={{ position: 'absolute', top: 0, left: 0, width: '100%', height: '100%', backgroundColor: '#0000008c' }} />
        </Appear>
        <Appear as="box" from={8}>
          <DialogPopup
            testId={testId}
            aria-label={title}
            style={{ display: 'flex', flexDirection: 'column', gap: 12, width, padding: 16, borderRadius: radius.composer, backgroundColor: colors.surface1, boxShadow: floating(dark), fontFamily: font }}
          >
            <Text size="base" weight={600}>{title}</Text>
            {children}
          </DialogPopup>
        </Appear>
      </DialogPortal>
    </Dialog>
  )
}

/** The row of a box's buttons, the one that goes ahead last. */
export function BoxButtons({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end', gap: 8 }}>{children}</div>
}

/** Something to be told, with only OK to answer. */
export function Notice({ title, detail, onClose }: { title: string; detail: string; onClose: () => void }) {
  return (
    <Box title={title} onClose={onClose}>
      <Text tone="muted">{detail}</Text>
      <BoxButtons>
        <PressButton testId="notice-ok" kind="primary" onPress={onClose}>OK</PressButton>
      </BoxButtons>
    </Box>
  )
}
