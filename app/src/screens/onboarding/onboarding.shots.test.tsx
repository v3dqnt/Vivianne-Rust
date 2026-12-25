// Pictures of each step, for design review. Skipped unless VIV_SHOTS names a folder to write them to.
import { test } from 'bun:test'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { Surface, ThemeProvider } from '../../ui/theme'
import type { CodingAgent } from '../../bridge'
import type { OnboardingCalls } from './calls'
import { Onboarding } from './Onboarding'

const out = process.env.VIV_SHOTS
const agent = (id: string, name: string, ready: boolean): CodingAgent => ({ id, name, description: '', launcher: id, available: true, ready, signedIn: ready && id !== 'codex', status: ready ? 'Ready' : 'Not set up' })
const fake: OnboardingCalls = {
  done: () => false,
  finish: () => {},
  agents: async () => [agent('claude', 'Claude Code', true), agent('codex', 'Codex CLI', true), agent('gemini', 'Gemini CLI', false), agent('opencode', 'OpenCode', true)],
  sessions: async () => [],
  importSession: async () => 'thread',
  check: async () => ({ state: 'signedIn' }),
  signIn: async () => ({ state: 'signedIn' }),
  providers: async () => ({ cloud: ['OpenAI', 'Anthropic', 'Google', 'OpenRouter', 'Groq', 'Mistral'].map(name => ({ id: name.toLowerCase(), name, connected: name === 'Anthropic', saved: false, sourceLabel: '' })), custom: [] }),
  saveKey: async () => {},
  github: { configured: () => true, account: async () => null, begin: async () => ({ user_code: 'WDJB-MJHT', verification_uri: 'https://github.com/login/device' }), finish: () => new Promise<string>(() => {}), cancel: () => {} },
}

test.skipIf(!out)('pictures of the four steps', async () => {
  const screen = await mount(
    <ThemeProvider>
      <Surface>
        <Onboarding calls={fake} folder="/p" browse={() => {}} onDone={() => {}} />
      </Surface>
    </ThemeProvider>,
    1100,
    680,
  )
  const shot = async (name: string) => {
    await Bun.sleep(700)
    screen.renderer.flush()
    screen.renderer.captureScreenshot?.(join(out!, `${name}.png`))
  }
  await shot('1-account')
  await screen.press('github-connect')
  await screen.until(() => screen.there('github-code'))
  await shot('1b-github-code')
  await screen.press('next')
  await screen.until(() => screen.there('pick-claude'))
  await shot('2-import')
  await screen.press('next')
  await screen.until(() => screen.there('connect-codex'))
  await screen.press('provider-openai')
  await shot('3-connect')
  await screen.press('next')
  await shot('4-tour')
  await screen.press('tour-next')
  await screen.press('tour-next')
  await shot('4-tour-region3')
  screen.unmount()
}, 120_000)
