// One choice for every diff: one column or two. It is kept with the app's other diff choices, so it holds across pages
// and launches.
import { useState } from 'react'
import { diffSplit } from '../bridge'

export function useSplit(): [boolean, () => void] {
  const [split, setSplit] = useState(() => {
    try {
      return diffSplit.get()
    } catch {
      return false
    }
  })
  return [
    split,
    () => {
      const next = !split
      setSplit(next)
      try {
        diffSplit.set(next)
      } catch {
        // The choice holds for now, and is not kept.
      }
    },
  ]
}
