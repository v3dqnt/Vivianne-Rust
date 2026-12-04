// The repository's releases. Their notes are a stranger's text, shown as written.
import { Read, Section } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import type { GitRepository } from './Git'

export function Releases({ repo }: { repo: GitRepository }) {
  const of = useResource(() => repo.releases())
  return (
    <Read of={of}>
      {found => (
        <>
          {found.rows.length === 0 && <Text tone="subtle">No releases.</Text>}
          {found.rows.map(release => (
            <Section key={release.id} title={release.name || release.tag} hint={[release.tag, release.published, release.draft ? 'draft' : '', release.prerelease ? 'pre-release' : ''].filter(Boolean).join(' · ')}>
              {release.body && <Text tone="muted">{release.body.slice(0, 4000)}</Text>}
              {release.assets.map(asset => <Text key={asset.url} size="xs" tone="subtle">{`${asset.name} · ${asset.megabytes} MB · ${asset.downloads} downloads`}</Text>)}
            </Section>
          ))}
        </>
      )}
    </Read>
  )
}
