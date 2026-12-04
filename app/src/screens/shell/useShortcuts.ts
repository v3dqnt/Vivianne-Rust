// What the saved shortcuts do in the window.
import { useEffect, useMemo, useRef } from 'react'
import { settings } from '../../bridge'
import { pressed } from './keys'
import type { Session } from './session'

/** By the shortcut's id in the table. */
export type Actions = Record<string, () => void>

export function useShortcuts(session: Session, actions: Actions, savedAgain: unknown) {
  // Read again when `savedAgain` changes: the keys are changed in Settings.
  const table = useMemo(() => settings.layout().shortcuts, [savedAgain])
  const latest = useRef(actions)
  latest.current = actions
  useEffect(
    () =>
      session.keys.listen(event => {
        const row = table.find(shortcut => pressed(shortcut.keys, event))
        const action = row && latest.current[row.id]
        if (!action) return
        event.preventDefault()
        action()
      }),
    [session, table],
  )
}
