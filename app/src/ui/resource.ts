// Something read from Rust for a screen, and the things done to it: what was found, what is running, what went wrong.
import { useCallback, useEffect, useRef, useState } from 'react'
import { remember, seen } from './kept'

const same = (a: unknown, b: unknown) => {
  if (a === b) return true
  try {
    return JSON.stringify(a) === JSON.stringify(b)
  } catch {
    return false
  }
}

export const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

export interface Resource<T> {
  /** What was last read. `undefined` until the first read comes back. */
  data: T | undefined
  /** The action that is running, in words. */
  busy: string | null
  /** What the last action answered. */
  said: string | null
  problem: string | null
  reload: () => Promise<void>
  /** Does one thing, shows what it answered or why it failed, and reads again. Whether it worked. */
  run: (label: string, work: () => unknown) => Promise<boolean>
}

/**
 * `read` is looked at again every `every` milliseconds while the screen shows. A new `key` starts over. With `keep`,
 * what was read is kept under it and `key` while the app runs, and shown at once the next time while it is read again.
 */
export function useResource<T>(read: () => T | Promise<T>, key = '', every?: number, keep?: string): Resource<T> {
  const name = keep === undefined ? null : `${keep} ${key}`
  const [data, setData] = useState<T | undefined>(() => (name ? seen<T>(name) : undefined))
  const keptAs = useRef(name)
  keptAs.current = name
  const [busy, setBusy] = useState<string | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const [readProblem, setReadProblem] = useState<string | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const latest = useRef(read)
  latest.current = read
  const asked = useRef(0)
  const alive = useRef(true)
  const running = useRef(false)

  const reload = useCallback(async () => {
    const mine = ++asked.current
    try {
      const next = await latest.current()
      // An older read that finishes late says nothing.
      if (!alive.current || mine !== asked.current) return
      // A read that finds what was already shown changes nothing, so a polled screen is not drawn again for it.
      if (keptAs.current) remember(keptAs.current, next)
      setData(shown => (same(shown, next) ? shown : next))
      setReadProblem(null)
    } catch (error) {
      if (alive.current && mine === asked.current) setReadProblem(words(error))
    }
  }, [])

  useEffect(() => {
    alive.current = true
    setData(keptAs.current ? seen<T>(keptAs.current) : undefined)
    setProblem(null)
    setSaid(null)
    void reload()
    const timer = every ? setInterval(() => void reload(), every) : null
    return () => {
      alive.current = false
      if (timer) clearInterval(timer)
    }
  }, [key, every, reload])

  const run = useCallback(
    async (label: string, work: () => unknown) => {
      if (running.current) return false
      running.current = true
      setBusy(label)
      setProblem(null)
      setSaid(null)
      let worked = true
      try {
        const answer = await work()
        if (alive.current && typeof answer === 'string' && answer) setSaid(answer)
      } catch (error) {
        worked = false
        if (alive.current) setProblem(words(error))
      }
      await reload()
      running.current = false
      if (alive.current) setBusy(null)
      return worked
    },
    [reload],
  )

  return { data, busy, said, problem: problem ?? readProblem, reload, run }
}
