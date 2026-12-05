// How many boxes and menus float over the window. Escape belongs to the topmost of them, so a page that also answers
// Escape waits until none is open.
import { useEffect } from 'react'

let open = 0

/** Counts the caller as open while it is drawn. */
export function useOverlay() {
  useEffect(() => {
    open += 1
    return () => void (open -= 1)
  }, [])
}

/** Whether a box or a menu is open over the window. */
export const overlayOpen = () => open > 0
