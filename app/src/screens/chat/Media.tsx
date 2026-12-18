// What the agent made with generate_media, shown under its row: a picture drawn in place, and a clip or a sound as a
// card that opens in the system's own player (the window draws no video or sound of its own). The files live under
// ~/.viv/agent/media; the tool's answer names them, one `Saved <kind> to <path>` line each.
import { memo } from 'react'
import { native } from '../../bridge/native'
import { PressButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export interface MadeFile {
  kind: 'image' | 'video' | 'audio'
  path: string
}

/** The files a generate_media answer names. */
export function madeFiles(output: string): MadeFile[] {
  const found: MadeFile[] = []
  for (const line of output.split(String.fromCharCode(10))) {
    const m = /^Saved (image|video|audio) to (.+)$/.exec(line.trim())
    if (m) found.push({ kind: m[1] as MadeFile['kind'], path: m[2]! })
  }
  return found
}

/** A picture a tool read or took and handed back inside its result, with its type. */
export interface ReadShot {
  data: string
  type: string
}

/** The picture in a result's details (`image_base64` and `media_type`), when there is one. */
export function readImage(details: unknown): ReadShot | null {
  const given = (details ?? {}) as { image_base64?: unknown; media_type?: unknown }
  if (typeof given.image_base64 !== 'string' || given.image_base64 === '') return null
  return { data: given.image_base64, type: typeof given.media_type === 'string' && given.media_type.startsWith('image/') ? given.media_type : 'image/png' }
}

export const ReadImage = memo(function ReadImage({ shot }: { shot: ReadShot }) {
  const { colors } = useLook()
  return (
    <div testId="read-image" style={{ display: 'flex', flexDirection: 'column', paddingTop: 4, paddingBottom: 6 }}>
      <img src={`data:${shot.type};base64,${shot.data}`} objectFit="contain" style={{ width: 360, height: 270, borderRadius: radius.surface, backgroundColor: colors.surface1 }} />
    </div>
  )
})

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

function Played({ file }: { file: MadeFile }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, padding: 10, borderRadius: radius.surface, backgroundColor: colors.surface1, maxWidth: 420 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 36, height: 36, flexShrink: 0, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
        <Icon name={file.kind === 'video' ? 'frame' : 'mic'} color={colors.inkMuted} size={16} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
        <Text size="sm" weight={500} oneLine>{fileName(file.path)}</Text>
        <Text size="xs" tone="subtle">{file.kind === 'video' ? 'Video' : 'Audio'} · plays in your system player</Text>
      </div>
      <PressButton testId={`media-play-${fileName(file.path)}`} onPress={() => native.openMedia(file.path, false)}>Play</PressButton>
      <PressButton testId={`media-show-${fileName(file.path)}`} kind="quiet" onPress={() => native.openMedia(file.path, true)}>Show</PressButton>
    </div>
  )
}

export const MadeMedia = memo(function MadeMedia({ output }: { output: string }) {
  const { colors } = useLook()
  const files = madeFiles(output)
  if (files.length === 0) return null
  return (
    <div testId="made-media" style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 8, paddingTop: 4, paddingBottom: 6 }}>
      {files.map(file =>
        file.kind === 'image' ? (
          <div key={file.path} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <img testId={`media-image-${fileName(file.path)}`} src={file.path} objectFit="contain" style={{ width: 320, height: 320, borderRadius: radius.surface, backgroundColor: colors.surface1 }} />
            <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
              <PressButton testId={`media-open-${fileName(file.path)}`} kind="quiet" onPress={() => native.openMedia(file.path, false)}>Open</PressButton>
              <PressButton testId={`media-show-${fileName(file.path)}`} kind="quiet" onPress={() => native.openMedia(file.path, true)}>Show in folder</PressButton>
            </div>
          </div>
        ) : (
          <Played key={file.path} file={file} />
        ),
      )}
    </div>
  )
})
