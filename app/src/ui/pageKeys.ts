// The keys of a page that lists things: j and k move, Enter opens, v marks viewed, / searches, ? lists the keys. They
// do nothing while a box to type in has the focus or a dialog is open.
import { useEffect, useRef } from 'react'
import type { KeyEvent } from '@gpuix/react'
import { typingNow } from './focus'
import { overlayOpen } from './overlays'

export type PageKeys = { listen: (listener: (event: KeyEvent) => void) => () => void }

export interface KeyActions {
  next?: () => void
  previous?: () => void
  open?: () => void
  viewed?: () => void
  search?: () => void
  help?: () => void
}

/** Which action a key is, or none. */
export function actionOf(event: Pick<KeyEvent, 'key' | 'modifiers'>): keyof KeyActions | null {
  const held = event.modifiers
  if (held?.ctrl || held?.alt || held?.cmd) return null
  const key = event.key?.toLowerCase()
  if (key === '?' || (key === '/' && held?.shift)) return 'help'
  if (held?.shift) return null
  return ({ j: 'next', k: 'previous', enter: 'open', v: 'viewed', '/': 'search' } as const)[key as 'j'] ?? null
}

/** The keys of a page's list, on while the page is drawn. `keys` is the window's; none means no keys. */
export function usePageKeys(keys: PageKeys | undefined, actions: KeyActions) {
  const latest = useRef(actions)
  latest.current = actions
  useEffect(() => {
    if (!keys) return
    return keys.listen(event => {
      if (typingNow() || overlayOpen()) return
      const action = actionOf(event)
      const run = action && latest.current[action]
      if (!run) return
      event.preventDefault?.()
      run()
    })
  }, [keys])
}

/** What each key does, for the box `?` opens. */
export const KEY_LIST: readonly { keys: string; does: string }[] = [
  { keys: 'j / k', does: 'Next and previous in the list' },
  { keys: 'Enter', does: 'Open the one picked' },
  { keys: 'v', does: 'Mark the file viewed, or take the mark off' },
  { keys: '/', does: 'Search' },
  { keys: '?', does: 'Show these keys' },
]
