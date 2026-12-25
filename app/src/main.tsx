// Starts the app: `bun run start [folder]`.
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { render } from '@gpuix/react'
import { explore, recordCrash, shutdown, showWindow, start, watchWindow } from './bridge'
import { realCalls } from './screens/onboarding/calls'
import { App } from './screens/shell/App'
import { createSession } from './screens/shell/session'
import { framed } from './ui/frame'
import { compiled, native } from './bridge/where'

const helper = process.platform === 'win32' ? 'viv-sandbox-run.exe' : 'viv-sandbox-run'
start(native(helper))
watchWindow()
const started = Date.now()
const uptime = () => `${Math.round((Date.now() - started) / 1000)}s into the run`
// A failure in one place is written down and the app carries on, instead of the whole window dying of it.
const record = (kind: string, text: string, stack = '') => {
  try {
    recordCrash(`${kind}: ${text} (${uptime()})`, kind, stack)
  } catch {
    // nothing more can be done about a failure to write a failure down
  }
}
// Whatever ends the app leaves its reason: who asked it to exit, which signal arrived, or the code it left with.
const exitNow = process.exit.bind(process)
process.exit = ((code?: number) => {
  if (code) record('exit requested', `code ${code}`, new Error().stack ?? '')
  return exitNow(code)
}) as typeof process.exit
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP', 'SIGBREAK'] as const) {
  process.on(signal, () => {
    record('signal', signal)
    exitNow(1)
  })
}
// Closing the last window ends the process; Rust is told first.
process.on('exit', code => {
  if (code !== 0) record('exit', `the app left with code ${code}`)
  shutdown()
})
process.on('uncaughtException', error => record('uncaught', String(error?.message ?? error), String(error?.stack ?? '')))
process.on('unhandledRejection', reason => record('unhandled rejection', String((reason as Error)?.message ?? reason), String((reason as Error)?.stack ?? '')))

// An invitation link (the website opens `vivianne://join?…`) opens the Multiplayer page with it, in the usual folder.
const given = process.argv[2]
const invite = given && /^(vivianne:\/\/join\?|https:\/\/invite\.ninesi\.xyz\/?#)/.test(given) ? given : undefined
// With no folder given, a program from source opens the repository it is in, and an installed one the person's home.
const folder = resolve(invite || !given ? (compiled ? homedir() : join(import.meta.dir, '..', '..')) : given)
const session = createSession(folder)
session.app.start()
// `GPUIX_BACKGROUND=1` opens the window behind the one in front, for checking that it starts.
render(<App session={session} at={invite ? { name: 'pair', link: invite } : session.begin()} shared={explore()} onboarding={{ calls: realCalls, folder }} />, { title: 'Vivianne', width: 1100, height: 680, titlebarTransparent: framed, focus: process.env.GPUIX_BACKGROUND !== '1', onKeyDown: session.keys.press })
// A launcher that hides its children (`bun run start`) makes the system ignore the first request to show the window, so
// it is asked again until it is there. Only when it was meant to be in front.
if (process.env.GPUIX_BACKGROUND !== '1') {
  let tries = 0
  const ask = setInterval(() => {
    if (showWindow() || ++tries > 25) clearInterval(ask)
  }, 200)
}
