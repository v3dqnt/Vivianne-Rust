// The small characters and their animations.
import { useEffect, useState } from 'react'
import { Choice } from '../../../ui/controls'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Group } from '../Group'

function Playing({ api, name, animation }: { api: PageProps['api']; name: string; animation: string }) {
  const of = useResource(() => api.characters.frames(name, animation), `${name}/${animation}`)
  const [at, setAt] = useState(0)
  const frames = of.data
  useEffect(() => {
    if (!frames || frames.paths.length < 2) return
    const timer = setInterval(() => setAt(n => n + 1), Math.max(frames.ms, 40))
    return () => clearInterval(timer)
  }, [frames])
  return (
    <Read of={of}>
      {found => (found.paths.length ? <img testId="frame" src={found.paths[at % found.paths.length]!} style={{ width: 128, height: 128 }} /> : <Text tone="subtle">No frames.</Text>)}
    </Read>
  )
}

export function CharactersPage({ api }: PageProps) {
  const of = useResource(() => api.characters.offered())
  const [name, setName] = useState('')
  const [animation, setAnimation] = useState('')
  return (
    <Read of={of}>
      {offered => {
        const who = name || offered.names[0]
        const what = animation || offered.animations[0]
        if (!who || !what) return <Text tone="subtle">No characters.</Text>
        return (
          <Group hint="Preview each character and its animations.">
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
              <Choice testId="character" options={offered.names} value={who} onPick={setName} />
            </div>
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
              <Choice testId="animation" options={offered.animations} value={what} onPick={setAnimation} />
            </div>
            <Playing key={`${who}/${what}`} api={api} name={who} animation={what} />
          </Group>
        )
      }}
    </Read>
  )
}
