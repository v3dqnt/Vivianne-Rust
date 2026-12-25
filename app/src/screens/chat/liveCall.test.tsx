// The box while a live call runs: what it says it is doing, the words, and the one way out.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { LiveCall, callStatus } from './LiveCall'

const call = { mode: 'live' as const, ready: true, heard: '', said: '' }

test('the status names what the call is doing', () => {
  expect(callStatus({ ...call, ready: false }, false)).toBe('Connecting…')
  expect(callStatus(call, false)).toBe('Listening')
  expect(callStatus({ ...call, heard: 'hi' }, false)).toBe('Heard you')
  expect(callStatus({ ...call, heard: 'hi', said: 'hello' }, false)).toBe('Vivianne')
  expect(callStatus({ ...call, said: 'hello' }, true)).toBe('Working on it…')
})

test('it shows the words and ending the call is one press', async () => {
  let ended = 0
  const screen = await mount(<LiveCall call={{ ...call, heard: 'list the files', said: 'Three files.' }} working={false} onEnd={() => void ended++} />)
  await screen.shows('list the files')
  await screen.shows('Three files.')
  await screen.press('live-end')
  expect(ended).toBe(1)
  screen.unmount()
}, 120_000)

test('the controls given to it stay on screen during the call', async () => {
  const screen = await mount(<LiveCall call={call} working={false} onEnd={() => {}} controls={<div testId="stand-in">Model here</div>} />)
  await screen.shows('Model here')
  screen.unmount()
}, 120_000)
