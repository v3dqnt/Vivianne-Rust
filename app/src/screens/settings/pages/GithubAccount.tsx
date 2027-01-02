// The GitHub account Reviews and Issues act as: signed in with a code entered on github.com, and signed out here.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Text } from '../../../ui/text'
import { cancel, forget, start, useGithubLogin } from '../../../ui/useGithubLogin'
import type { SettingsBackend } from '../backend'
import { Item, Section, TINT } from '../List'

export function GithubAccount({ api }: { api: SettingsBackend }) {
  const { github } = api
  const { device, login, problem, busy, configured, open } = useGithubLogin(github)
  const [outProblem, setOutProblem] = useState<string | null>(null)
  const out = async () => {
    try {
      await github.signOut()
      forget()
      setOutProblem(null)
    } catch (error) {
      setOutProblem(error instanceof Error ? error.message : String(error))
    }
  }
  const detail = login ? `Signed in as ${login}` : device ? `Enter ${device.user_code} at ${device.verification_uri.replace('https://', '')}` : 'Reviews and issues use your own GitHub access'
  return (
    <Section title="GitHub account">
      <Item icon="github" color={TINT.grey} title="GitHub" detail={detail} end={
        login ? (
          <PressButton testId="github-sign-out" kind="quiet" onPress={() => void out()}>Sign out</PressButton>
        ) : device ? (
          <>
            <PressButton testId="github-open" kind="quiet" onPress={() => api.openAddress(open(device.verification_uri))}>Open GitHub</PressButton>
            <PressButton testId="github-cancel" kind="quiet" onPress={() => cancel(github)}>Cancel</PressButton>
          </>
        ) : configured ? (
          <PressButton testId="github-connect" kind="primary" onPress={() => void start(github, api.openAddress)}>Connect</PressButton>
        ) : (
          <Text size="xs" tone="subtle">Not set up in this build</Text>
        )
      } />
      {(problem ?? outProblem) && <Text tone="danger">{problem ?? outProblem}</Text>}
    </Section>
  )
}
