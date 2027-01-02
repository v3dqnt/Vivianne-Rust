// Connecting GitHub: the person is shown a short code and enters it on github.com; Vivianne waits and is told when it is
// done. Nothing is typed here and no secret passes through the window.
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { cancel, start, useGithubLogin } from '../../ui/useGithubLogin'
import { radius, useLook } from '../../ui/theme'
import type { OnboardingCalls } from './calls'

export function GithubConnect({ calls, browse }: { calls: OnboardingCalls; browse: (address: string) => void }) {
  const { colors } = useLook()
  const { device, login, problem, busy, configured, open } = useGithubLogin(calls.github)
  const connect = () => void start(calls.github, browse)

  const card = { display: 'flex', flexDirection: 'column', gap: 6, padding: 10, borderRadius: radius.control, backgroundColor: colors.surface2 } as const
  if (!configured) {
    return (
      <div testId="github-unset" style={card}>
        <Text weight={500}>GitHub</Text>
        <Text size="xs" tone="subtle">Signing in to GitHub is not set up in this build yet. Pull requests and issues work through the GitHub command line meanwhile.</Text>
      </div>
    )
  }
  if (login) {
    return (
      <div testId="github-connected" style={card}>
        <Text weight={500}>GitHub</Text>
        <Text size="xs" tone="accent">{`Connected as ${login}.`}</Text>
      </div>
    )
  }
  return (
    <div style={card}>
      <Text weight={500}>GitHub</Text>
      {device ? (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <Text size="xs" tone="muted">{`Enter this code at ${device.verification_uri.replace('https://', '')}:`}</Text>
          <Text testId="github-code" size="title" weight={600} mono>{device.user_code}</Text>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <PressButton testId="github-open" kind="quiet" onPress={() => browse(open(device.verification_uri))}>Open GitHub again</PressButton>
            <PressButton testId="github-cancel" kind="quiet" onPress={() => cancel(calls.github)}>Cancel</PressButton>
            <Text size="xs" tone="subtle">Waiting for you to approve it…</Text>
          </div>
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, alignItems: 'start' }}>
          <Text size="xs" tone="subtle">Lets Vivianne read your pull requests and issues, with only the access you give it.</Text>
          <PressButton testId="github-connect" onPress={connect}>Connect GitHub</PressButton>
        </div>
      )}
      {problem && <Text size="xs" tone="danger">{problem}</Text>}
    </div>
  )
}
