// Where the branch stands, here and on GitHub, and opening a pull request for it.
import { useState } from 'react'
import { PressButton } from '../../ui/button'
import { Switch } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Line, Read, Section } from '../../ui/page'
import { useResource, type Resource } from '../../ui/resource'
import { Text } from '../../ui/text'
import type { GitRepository } from './Git'

const MOVES = { pull: 'Pull', push: 'Push', sync: 'Pull, then push' } as const

type Suggest = (base: string, branch: string) => Promise<{ title: string; body: string }>

function NewPull({ repo, suggest, of, wanted }: { repo: GitRepository; suggest: Suggest; of: Resource<unknown>; wanted: { branch: string; base: string; needsPush: boolean } }) {
  const [title, setTitle] = useState('')
  const [body, setBody] = useState('')
  const [draft, setDraft] = useState(false)
  return (
    <Section title="New pull request" hint={`${wanted.branch} into ${wanted.base}${wanted.needsPush ? '. The branch is pushed first.' : ''}`}>
      <Field testId="pull-title" label="Title" value={title} placeholder="Title" onChange={setTitle} />
      <Field testId="pull-body" label="Description" value={body} placeholder="Description" rows={4} onChange={setBody} />
      <Line label="Open it as a draft">
        <Switch testId="pull-draft" label="Draft" on={draft} onChange={setDraft} />
      </Line>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
        <PressButton testId="pull-write" kind="quiet" onPress={() => void of.run('Writing', async () => {
          const written = await suggest(wanted.base, wanted.branch)
          setTitle(written.title)
          setBody(written.body)
        })}>Write it from the commits</PressButton>
        <PressButton testId="pull-open" kind="primary" onPress={() => void of.run('Opening the pull request', () => {
          if (!title.trim()) throw new Error('Write a title.')
          return repo.openPull({ ...wanted, title: title.trim(), body: body.trim(), draft })
        })}>Open pull request</PressButton>
      </div>
    </Section>
  )
}

export function Overview({ repo, suggest }: { repo: GitRepository; suggest: Suggest }) {
  const of = useResource(() => repo.overview(true))
  return (
    <Read of={of}>
      {seen => {
        if (!seen) return <Text tone="subtle">This folder is not a git repository.</Text>
        const { local, github } = seen
        const checks = github.pr ? `#${github.pr.number} ${github.pr.draft ? 'draft' : github.pr.state}, checks ${github.pr.checks}` : 'none for this branch'
        return (
          <>
            <Section title={local.branch} hint={local.remote ?? 'No remote'}>
              <Line label={`${local.changed} changed, ${local.ahead} ahead, ${local.behind} behind`} hint={`${local.localBranches} local branches`}>
                {local.sync && <PressButton testId="sync" onPress={() => void of.run(MOVES[local.sync!], () => repo.sync(local.sync!))}>{MOVES[local.sync]}</PressButton>}
                <PressButton testId="git-refresh" kind="quiet" onPress={() => void of.reload()}>Refresh</PressButton>
              </Line>
            </Section>
            {github.repo && (
              <Section title={github.repo}>
                <Line label={`Pull request: ${checks}`} hint={github.pr?.failing.join(', ') || undefined} />
                <Line label={`${github.openPrs ?? '?'} open pull requests, ${github.openIssues ?? '?'} open issues, ${github.failingRuns ?? '?'} failing runs`} />
              </Section>
            )}
            {seen.newPull && <NewPull repo={repo} suggest={suggest} of={of} wanted={seen.newPull} />}
          </>
        )
      }}
    </Read>
  )
}
