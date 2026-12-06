// Where the open chat's message box is, so that a shortcut can put typing there.
import { createContext, type RefObject } from 'react'

export interface MessageBox {
  focus: (() => void) | null
  /** Asked for before there was a box: the next one takes it. */
  wanted: boolean
}

export const MessageBoxContext = createContext<RefObject<MessageBox> | null>(null)
