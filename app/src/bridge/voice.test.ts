import { expect, test } from 'bun:test'
// Starting a session is not tried here: it would use the real keychain's OpenAI key and the real microphone.
import { voice } from './index'

test('nothing is running at the start, and stopping or answering with nothing running is harmless', () => {
  expect(voice.running()).toBe(false)
  voice.stop()
  voice.answer('c1', 'text')
  expect(voice.running()).toBe(false)
})
