// Settings, in a box over most of the window.
import { Dialog, DialogBackdrop, DialogPopup, DialogPortal, useWindowSize } from '@gpuix/react'
import { IconButton } from '../../ui/button'
import { radius, useLook } from '../../ui/theme'
import { Settings } from '../settings/Settings'

const between = (low: number, n: number, high: number) => Math.min(Math.max(n, low), high)

export function SettingsBox({ folder, onClose }: { folder: string; onClose: () => void }) {
  const { colors, font } = useLook()
  const window = useWindowSize()
  // At least a readable size, at most a comfortable reading width.
  const width = between(840, window.width - 96, 1400)
  const height = between(560, window.height - 96, 960)
  return (
    <Dialog open onOpenChange={open => !open && onClose()}>
      <DialogPortal>
        <DialogBackdrop style={{ position: 'absolute', top: 0, left: 0, width: '100%', height: '100%', backgroundColor: '#00000080' }} />
        <DialogPopup aria-label="Settings" style={{ display: 'flex', flexDirection: 'row', position: 'relative', width, height, overflow: 'hidden', borderRadius: radius.composer, borderWidth: 1, borderColor: colors.hairlineStrong, backgroundColor: colors.surface1, fontFamily: font }}>
          <Settings folder={folder} />
          <div style={{ display: 'flex', position: 'absolute', top: 8, right: 8 }}>
            <IconButton testId="settings-close" icon="close" label="Close Settings" onPress={onClose} />
          </div>
        </DialogPopup>
      </DialogPortal>
    </Dialog>
  )
}
