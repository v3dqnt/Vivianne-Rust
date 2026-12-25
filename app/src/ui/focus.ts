// Whether a box to type in has the focus, so a page's own keys (j, k, /) leave the typing alone. Counted like
// `overlays.ts` counts boxes: a box marks itself while it has the focus.
import { useEffect, useRef } from 'react'

let typing = 0

/** Whether the person is typing in a box. */
export const typingNow = () => typing > 0

/** The two handlers a text box passes to its input: it counts as typing from focus to blur, or to its going away. */
export function useTypingMark() {
  const has = useRef(false)
  useEffect(
    () => () => {
      if (has.current) typing -= 1
      has.current = false
    },
    [],
  )
  return {
    onFocus: () => {
      if (!has.current) typing += 1
      has.current = true
    },
    onBlur: () => {
      if (has.current) typing -= 1
      has.current = false
    },
  }
}
