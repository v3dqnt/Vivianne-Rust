// Keys pressed anywhere in the window, handed to whoever listens, and whether one is a saved shortcut.
import type { KeyEvent } from '@gpuix/react'

export function createKeys() {
  const listeners = new Set<(event: KeyEvent) => void>()
  return {
    /** The window's own key handler. */
    press: (event: KeyEvent) => {
      for (const listener of listeners) listener(event)
    },
    /** Returns how to stop listening. */
    listen: (listener: (event: KeyEvent) => void): (() => void) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
  }
}

/** Whether `event` is the chord `keys`, written as the table of shortcuts writes it: `Mod+Shift+N`. `Mod` is Cmd on a
 * Mac and Ctrl elsewhere. */
export function pressed(keys: string, event: KeyEvent, mac = process.platform === 'darwin'): boolean {
  const parts = keys.split('+')
  const key = parts.pop()?.toLowerCase()
  const held = event.modifiers
  return (
    !!key &&
    event.key?.toLowerCase() === key &&
    !!held?.ctrl === (parts.includes('Ctrl') || (!mac && parts.includes('Mod'))) &&
    !!held?.cmd === (mac && parts.includes('Mod')) &&
    !!held?.alt === parts.includes('Alt') &&
    !!held?.shift === parts.includes('Shift')
  )
}
