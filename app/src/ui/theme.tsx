// The look every control draws with, read from Rust once the window is there.
import { createContext, useContext, useState, type ReactNode } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import { theme } from '../bridge'
import type { Look } from '../bridge'

const Context = createContext<Look | null>(null)

export function ThemeProvider({ children }: { children: ReactNode }) {
  const renderer = useGpuixRequired()
  const [look] = useState(() => {
    // Before anything is drawn: a family registered late is not picked up.
    for (const font of theme.fontFiles()) renderer.registerFont?.(font)
    // GPUIX cannot yet say what the system is set to, so "match the system" draws dark.
    return theme.look(true)
  })
  return <Context.Provider value={look}>{children}</Context.Provider>
}

export function useLook(): Look {
  const look = useContext(Context)
  if (!look) throw new Error('there is no theme above this')
  return look
}

/** The ground a window is drawn on. */
export function Surface({ children }: { children: ReactNode }) {
  const { colors, font } = useLook()
  return <div style={{ display: 'flex', flexDirection: 'row', width: '100%', height: '100%', backgroundColor: colors.canvas, fontFamily: font }}>{children}</div>
}

/** Corner radii (`DESIGN.md`, `rounded`). */
export const radius = { tab: 6, control: 8, surface: 12, composer: 16 } as const
