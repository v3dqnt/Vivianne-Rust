import { expect, test } from 'bun:test'
import { madeFiles, readImage } from './Media'

test('the files a generate_media answer names are found, and nothing else', () => {
  const said = ['Saved image to C:/Users/me/.viv/agent/media/2026-12-09/image-1.png', 'Saved audio to /home/me/.viv/agent/media/a.mp3', '(made with fal.ai xai/tts/v1)'].join(String.fromCharCode(10))
  expect(madeFiles(said)).toEqual([
    { kind: 'image', path: 'C:/Users/me/.viv/agent/media/2026-12-09/image-1.png' },
    { kind: 'audio', path: '/home/me/.viv/agent/media/a.mp3' },
  ])
  expect(madeFiles('Saved notes to x.txt')).toEqual([])
})

test('a picture inside a result is found, with its type', () => {
  expect(readImage({ image_base64: 'AAAA', media_type: 'image/jpeg' })).toEqual({ data: 'AAAA', type: 'image/jpeg' })
  expect(readImage({ image_base64: 'AAAA' })).toEqual({ data: 'AAAA', type: 'image/png' })
  expect(readImage({ kind: 'text' })).toBeNull()
  expect(readImage(null)).toBeNull()
})
