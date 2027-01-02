// One GitHub sign-in at a time for the whole window, shared by onboarding and Settings. The pending code lives here, not in
// a screen, so closing and reopening a screen shows the same code instead of starting a second flow.
import { useEffect, useState } from 'react'
import type { GithubDevice } from '../bridge'

export interface GithubApi {
  configured: () => boolean
  account: () => Promise<string | null>
  begin: () => Promise<GithubDevice>
  finish: () => Promise<string>
  cancel: () => void
}

interface Flow {
  device: GithubDevice | null
  login: string | null
  problem: string | null
  busy: boolean
}

let flow: Flow = { device: null, login: null, problem: null, busy: false }
const listeners = new Set<() => void>()
const set = (next: Partial<Flow>) => {
  flow = { ...flow, ...next }
  listeners.forEach(l => l())
}
const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Only a sign-in page on github.com is ever opened, whatever a response says. */
export const SAFE_ADDRESS = 'https://github.com/login/device'
export const addressToOpen = (uri: string): string => {
  try {
    const u = new URL(uri)
    return u.protocol === 'https:' && u.hostname === 'github.com' ? u.href : SAFE_ADDRESS
  } catch {
    return SAFE_ADDRESS
  }
}

export async function start(api: GithubApi, open: (address: string) => void): Promise<void> {
  if (flow.busy) return
  set({ busy: true, problem: null })
  try {
    const device = await api.begin()
    set({ device })
    try {
      open(addressToOpen(device.verification_uri))
    } catch {
      // The code stays on screen: the person can open the page themselves.
    }
    const login = await api.finish()
    set({ login, device: null, busy: false })
  } catch (error) {
    set({ device: null, busy: false, problem: words(error) })
  }
}

export const forget = () => set({ login: null })

/** Gives up on the code on screen. */
export function cancel(api: GithubApi) {
  api.cancel()
  set({ device: null, busy: false, problem: null })
}

export function useGithubLogin(api: GithubApi) {
  const [, tick] = useState(0)
  useEffect(() => {
    const l = () => tick(n => n + 1)
    listeners.add(l)
    return () => void listeners.delete(l)
  }, [])
  useEffect(() => {
    if (!api.configured() || flow.login || flow.busy) return
    void api.account().then(
      name => {
        // A read that started before a sign-in finished must not undo it.
        if (name && !flow.login) set({ login: name })
      },
      () => {},
    )
  }, [])
  return { ...flow, configured: api.configured(), open: addressToOpen }
}

/** For tests: a fresh window. */
export const resetGithubLogin = () => set({ device: null, login: null, problem: null, busy: false })
