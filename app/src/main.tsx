// Starts the app: `bun run start [folder]`.
import { join, resolve } from 'node:path'
import { render } from '@gpuix/react'
import { explore, shutdown, showWindow, start, watchWindow } from './bridge'
import { App } from './screens/shell/App'
import { createSession } from './screens/shell/session'
import { framed } from './ui/frame'

const helper = process.platform === 'win32' ? 'viv-sandbox-run.exe' : 'viv-sandbox-run'
start(resolve(import.meta.dir, '..', 'native', helper))
watchWindow()
// Closing the last window ends the process; Rust is told first.
process.on('exit', () => shutdown())

// An invitation link (the website opens `vivianne://join?…`) opens the Multiplayer page with it, in the usual folder.
const given = process.argv[2]
const invite = given && /^(vivianne:\/\/join\?|https:\/\/invite\.ninesi\.xyz\/?#)/.test(given) ? given : undefined
const session = createSession(resolve(invite || !given ? join(import.meta.dir, '..', '..') : given))
session.app.start()
// `GPUIX_BACKGROUND=1` opens the window behind the one in front, for checking that it starts.
render(<App session={session} at={invite ? { name: 'pair', link: invite } : session.begin()} shared={explore()} />, { title: 'Vivianne', width: 1100, height: 680, titlebarTransparent: framed, focus: process.env.GPUIX_BACKGROUND !== '1', onKeyDown: session.keys.press })
// A launcher that hides its children (`bun run start`) makes the system ignore the first request to show the window, so
// it is asked again until it is there. Only when it was meant to be in front.
if (process.env.GPUIX_BACKGROUND !== '1') {
  let tries = 0
  const ask = setInterval(() => {
    if (showWindow() || ++tries > 25) clearInterval(ask)
  }, 200)
}
