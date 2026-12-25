// The look every control draws with, read from Rust once the window is there.
import { createContext, useContext, useMemo, useState, type ReactNode } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import { theme } from '../bridge'
import type { Look } from '../bridge'

const Context = createContext<Look | null>(null)
const Again = createContext<() => void>(() => {})

export function ThemeProvider({ children, system }: {
  children: ReactNode
  /** For tests: what the system would have said, in place of what it does. */
  system?: Partial<Look>
}) {
  const renderer = useGpuixRequired()
  const [look, setLook] = useState(() => {
    // Before anything is drawn: a family registered late is not picked up.
    for (const font of theme.fontFiles()) renderer.registerFont?.(font)
    // GPUIX cannot yet say what the system is set to, so "match the system" draws dark.
    return { ...theme.look(true), ...system }
  })
  const again = useMemo(() => () => setLook({ ...theme.look(true), ...system }), [])
  return (
    <Again.Provider value={again}>
      <Context.Provider value={look}>{children}</Context.Provider>
    </Again.Provider>
  )
}

export function useLook(): Look {
  const look = useContext(Context)
  if (!look) throw new Error('there is no theme above this')
  return look
}

/** Reads the look again, after the appearance settings change. */
export const useRelook = () => useContext(Again)

/** The ground a window is drawn on. */
export function Surface({ children }: { children: ReactNode }) {
  const { colors, font } = useLook()
  return <div style={{ display: 'flex', flexDirection: 'row', width: '100%', height: '100%', backgroundColor: colors.canvas, fontFamily: font }}>{children}</div>
}

/** The second typeface, for what is read after the rest: hints, labels, figures, controls. It is compiled in, so it is
 * always there; the first is the look's own (General Sans, where the person has it). */
export const SECONDARY = 'Quicksand'

/** Corner radii (`DESIGN.md`, `rounded`). */
export const radius = { tab: 8, control: 8, row: 6, surface: 12, composer: 20 } as const
