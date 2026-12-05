// One file: as text, markdown or a picture, or the patch of what changed in it, and the programs it can open in.
import { useState } from 'react'
import type { files } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Read, Scroll } from '../../ui/page'
import { Patch } from '../../ui/patch'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Reply } from '../chat/Reply'
import { fill } from '../../ui/layout'

/** Longer files are cut for the screen. */
const SHOWN = 100_000

export function OpenedView({ path, calls, onBack }: { path: string; calls: typeof files; onBack: () => void }) {
  const { colors } = useLook()
  const file = useResource(() => calls.open(path), path)
  const standing = useResource(() => calls.standing(path), path, 3000)
  const apps = useResource(() => calls.apps())
  const [changes, setChanges] = useState(false)
  const diff = standing.data?.changes ?? standing.data?.branch
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 4, paddingLeft: 8, paddingRight: 8, flexShrink: 0 }}>
        <PressButton testId="file-back" kind="quiet" onPress={onBack}>Back</PressButton>
        {diff && <PressButton testId="file-changes" kind="quiet" selected={changes} onPress={() => setChanges(on => !on)}>{`Changes +${diff.added} −${diff.removed}`}</PressButton>}
        {apps.data?.map(app => <PressButton key={app.id} testId={`open-in-${app.id}`} kind="quiet" onPress={() => void apps.run('Opening', () => calls.openIn(path, app.id))}>{app.label}</PressButton>)}
      </div>
      <Scroll padding={8}>
        <Text size="xs" tone="subtle">{`${path}  ${file.data?.facts ?? ''}`}</Text>
        {standing.data?.said && <Text size="xs" tone="muted">{standing.data.said}</Text>}
        {apps.problem && <Text tone="danger">{apps.problem}</Text>}
        {changes && diff ? (
          <Patch testId="file-patch" patch={diff.patch} />
        ) : (
          <Read of={file}>
            {opened =>
              opened.kind === 'image' ? (
                <img src={path} style={{ width: '100%', maxHeight: 500 }} />
              ) : opened.kind === 'unavailable' ? (
                <Text tone="subtle">{opened.text || 'This file cannot be shown.'}</Text>
              ) : (
                <div testId="file-text" role="document" aria-label={opened.text.slice(0, 20_000)} style={{ display: 'flex', flexDirection: 'column', width: '100%' }}>
                  {opened.kind === 'markdown' ? (
                    <Reply source={opened.text.slice(0, SHOWN)} />
                  ) : (
                    <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 }}>{opened.text.slice(0, SHOWN)}</text>
                  )}
                </div>
              )
            }
          </Read>
        )}
      </Scroll>
    </div>
  )
}
