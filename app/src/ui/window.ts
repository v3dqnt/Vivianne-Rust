// Moving and sizing the window, for the platform where Vivianne draws its own title bar. GPUIX has no drag region and
// no way to close, so on Windows these are said to the window itself, as its system menu would say them.
import { dlopen, FFIType, ptr } from 'bun:ffi'

/** Whether the window has no title bar of the platform's, so the app draws the buttons and the places to drag it by.
 * Elsewhere the platform's own bar stays. */
export const framed = process.platform === 'win32'

const WM_SYSCOMMAND = 0x0112
const commands = {
  /** `SC_MOVE | HTCAPTION`: follow the pointer until the button is let go, snapping to screen edges as usual. */
  drag: 0xf012,
  minimize: 0xf020,
  maximize: 0xf030,
  restore: 0xf120,
  close: 0xf060,
} as const

const user32 = framed
  ? dlopen('user32.dll', {
      GetForegroundWindow: { args: [], returns: FFIType.u64 },
      GetWindowThreadProcessId: { args: [FFIType.u64, FFIType.ptr], returns: FFIType.u32 },
      IsZoomed: { args: [FFIType.u64], returns: FFIType.i32 },
      PostMessageW: { args: [FFIType.u64, FFIType.u32, FFIType.u64, FFIType.i64], returns: FFIType.i32 },
    }).symbols
  : null

/** Our window, while it is the one being used: every command follows a press in it. `null` otherwise, so that nothing
 * is ever said to another program's window. */
function ours() {
  if (!user32) return null
  const window = user32.GetForegroundWindow()
  const owner = new Uint32Array(1)
  user32.GetWindowThreadProcessId(window, ptr(owner))
  return owner[0] === process.pid ? window : null
}

/** Posted, not sent: the window lives on another thread, and moving it lasts as long as the button is held. */
function say(command: keyof typeof commands) {
  const window = ours()
  if (window !== null) user32!.PostMessageW(window, WM_SYSCOMMAND, BigInt(commands[command]), 0n)
}

export const frame = {
  drag: () => say('drag'),
  minimize: () => say('minimize'),
  /** Fills the screen, or goes back to the size it was. */
  zoom: () => {
    const window = ours()
    if (window !== null) say(user32!.IsZoomed(window) ? 'restore' : 'maximize')
  },
  close: () => say('close'),
}
