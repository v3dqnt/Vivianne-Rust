// The name and pictures shown in the app.
import { useState } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import type { PictureKind } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Keep } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Group } from '../Group'

export function AccountPage({ api }: PageProps) {
  const of = useResource(() => api.profile.page())
  const renderer = useGpuixRequired()
  const [chosen, setChosen] = useState<string | null>(null)
  // The picture is kept whole, centred: the largest frame that fits its shape.
  const pick = (which: PictureKind) =>
    of.run('Reading the picture', async () => {
      const [path] = (await renderer.promptForPaths?.({ files: true })) ?? []
      if (!path) return
      const picture = api.profile.check(which, path)
      await api.profile.keep(which, path, 1, picture.width / 2, picture.height / 2)
      setChosen(path)
    })
  return (
    <Read of={of}>
      {profile => (
        <Group>
          <Line label="Name" hint={`Shown as ${profile.initials}`}>
            <Keep key={profile.name} testId="profile-name" label="Name" initial={profile.name} action="Save" onKeep={name => void of.run('Saving', () => api.profile.setName(name))} />
          </Line>
          <Line label="Pictures" hint="Kept from the middle of the file you pick.">
            <PressButton testId="avatar" onPress={() => void pick('avatar')}>Choose a picture of you</PressButton>
            <PressButton testId="banner" onPress={() => void pick('banner')}>Choose a banner</PressButton>
            <PressButton testId="clear-pictures" kind="quiet" onPress={() => void of.run('Removing', () => api.profile.clearPictures())}>Remove both</PressButton>
          </Line>
          {profile.avatar && <img src={profile.avatar} style={{ width: 64, height: 64, borderRadius: 32 }} />}
          {chosen && <Text size="xs" tone="subtle">Saved.</Text>}
        </Group>
      )}
    </Read>
  )
}
