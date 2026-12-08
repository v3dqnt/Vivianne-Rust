// The window's own title bar, drawn like a Mac's: three round buttons at the top right, and empty room along the top
// that moves the window.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from './icon'
import { frame } from './window'

export { framed } from './window'

const DOUBLE = 400
const MARK = '#00000099'
let pressed = 0

/** Empty room that moves the window when dragged, and fills the screen on a second press. It takes what is left of a
 * row; anything in it is part of the handle, so put nothing there that is itself pressed. */
export function DragArea({ children }: { children?: React.ReactNode }) {
  return (
    <div
      testId="drag-area"
      onMouseDown={(event: { button?: number }) => {
        if (event.button) return
        const now = Date.now()
        const twice = now - pressed < DOUBLE
        pressed = twice ? 0 : now
        if (twice) frame.zoom()
        else frame.drag()
      }}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexGrow: 1, alignSelf: 'stretch', minWidth: 0, userSelect: 'none' }}
    >
      {children}
    </div>
  )
}

function Light({ testId, label, color, mark, marked, onPress }: { testId: string; label: string; color: string; mark: 'close' | 'minimize' | 'zoom'; marked: boolean; onPress: () => void }) {
  return (
    <Button testId={testId} aria-label={label} onClick={onPress} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 20, height: 32, flexShrink: 0, cursor: 'pointer', borderRadius: 6, hover: { opacity: 0.8 }, focusVisible: { outlineWidth: 2, outlineColor: color } }}>
      {/* The dot only shows: a filled box takes the press itself, so without this the dot was the one place not pressed. */}
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 12, height: 12, borderRadius: 6, backgroundColor: color, pointerEvents: 'none' }}>
        {marked && (mark === 'minimize' ? <div style={{ display: 'flex', width: 6, height: 2, backgroundColor: MARK, pointerEvents: 'none' }} /> : <Icon name={mark === 'close' ? 'close' : 'plus'} color={MARK} size={10} />)}
      </div>
    </Button>
  )
}

/** Minimize, fill the screen, and close: the Mac's order turned round, so that close is in the corner, as Windows has it.
 * Their marks show while the pointer is over any of them. */
export function TrafficLights() {
  const [over, setOver] = useState(false)
  return (
    <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0 }}>
      <Light testId="window-minimize" label="Minimize" color="#febc2e" mark="minimize" marked={over} onPress={frame.minimize} />
      <Light testId="window-zoom" label="Maximize or restore" color="#28c840" mark="zoom" marked={over} onPress={frame.zoom} />
      <Light testId="window-close" label="Close" color="#ff5f57" mark="close" marked={over} onPress={frame.close} />
    </div>
  )
}
