// The files that go with the next message: a card for each with its name and size, and a way to take it off that
// shows under the pointer.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { AttachedFile } from '../../bridge'
import { Icon } from '../../ui/icon'
import { Clipped, Text } from '../../ui/text'
import { soft } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'

export function Attachments({ files, onRemove }: { files: AttachedFile[]; onRemove: (path: string) => void }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
      {files.map(file => <Card key={file.path} file={file} onRemove={() => onRemove(file.path)} />)}
    </div>
  )
}

function Card({ file, onRemove }: { file: AttachedFile; onRemove: () => void }) {
  const { colors, scale, dark } = useLook()
  const [over, setOver] = useState(false)
  return (
    // The take-off disc rides on the card's corner, so there is room for it above and beside.
    <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', position: 'relative', paddingTop: 6, paddingRight: 6 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, width: 200 * scale, height: 48 * scale, paddingLeft: 6 * scale, paddingRight: 8 * scale, borderRadius: radius.surface, backgroundColor: colors.surface2, boxShadow: soft(dark) }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 32 * scale, height: 32 * scale, flexShrink: 0, borderRadius: radius.control, backgroundColor: colors.recess }}>
          <Icon name="file" color={colors.ink} size={16 * scale} />
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Clipped size="xs" weight={500}>{file.name}</Clipped>
          <Text size="label" tone="muted">{file.size}</Text>
        </div>
      </div>
      <Button
        testId={`detach-${file.path}`}
        aria-label={`Remove ${file.name}`}
        onClick={onRemove}
        style={{ position: 'absolute', top: 0, right: 0, display: 'flex', alignItems: 'center', justifyContent: 'center', width: 18, height: 18, borderRadius: 9, backgroundColor: colors.surface3, boxShadow: soft(dark), opacity: over ? 1 : 0, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { opacity: 1, outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        <Icon name="close" color={colors.ink} size={10} />
      </Button>
    </div>
  )
}
