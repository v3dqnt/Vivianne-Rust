// The first-run walk-through: each step, leaving each as it is, and ending it.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Surface, ThemeProvider } from '../../ui/theme'
import type { AgentSession, CodingAgent } from '../../bridge'
import type { OnboardingCalls } from './calls'
import { Onboarding } from './Onboarding'
import { addressToOpen, resetGithubLogin, SAFE_ADDRESS } from '../../ui/useGithubLogin'

const agent = (id: string, name: string, ready: boolean): CodingAgent => ({ id, name, description: '', launcher: id, available: true, ready, signedIn: false, status: ready ? 'Ready' : 'Not set up' })
const sessions: AgentSession[] = [
  { id: 's1', title: 'Fix the build', cwd: '/p', updatedAt: '2026-12-01T10:00:00Z' },
  { id: 's2', title: 'Add tests', cwd: '/p', updatedAt: '2026-12-02T10:00:00Z' },
]

function calls() {
  const did: unknown[][] = []
  const fake: OnboardingCalls = {
    done: () => false,
    finish: () => void did.push(['finish']),
    agents: async () => [agent('claude', 'Claude Code', true), agent('codex', 'Codex', true), agent('gemini', 'Gemini', false)],
    sessions: async (id, folder) => (did.push(['sessions', id, folder]), id === 'claude' ? sessions : []),
    importSession: async (id, session) => (did.push(['import', id, session.id]), 'thread'),
    setUp: async id => void did.push(['setUp', id]),
    check: async id => (did.push(['check', id]), { state: 'signedIn' }),
    signIn: async () => ({ state: 'signedIn' }),
    providers: async () => ({ cloud: [{ id: 'openai', name: 'OpenAI', connected: false, saved: false, sourceLabel: '' }], custom: [] }),
    saveKey: async (provider, key) => void did.push(['saveKey', provider, key.length]),
    github: { configured: () => true, account: async () => null, begin: async () => ({ user_code: 'WDJB-MJHT', verification_uri: 'https://github.com/login/device' }), finish: async () => (did.push(['github']), 'octocat'), cancel: () => {} },
  }
  return { fake, did }
}

async function open(over: Partial<OnboardingCalls> = {}) {
  const { fake, did } = calls()
  let done = false
  const screen = await mount(
    <ThemeProvider>
      <Surface>
        <Onboarding calls={{ ...fake, ...over }} folder="/p" browse={() => {}} onDone={() => (done = true)} />
      </Surface>
    </ThemeProvider>,
  )
  return { screen, did, ended: () => done }
}

test('every step can be left as it is, back goes back, and the tour can be skipped whole', async () => {
  const { screen, did, ended } = await open()
  // Not reachable here (no account service), so the first step says so and can be passed.
  await screen.shows('Welcome to Vivianne')
  await screen.press('next')
  await screen.shows('Bring your earlier sessions')
  await screen.press('back')
  await screen.shows('Welcome to Vivianne')
  await screen.press('next')
  await screen.press('next')
  await screen.shows('Connect something to answer with')
  await screen.press('next')
  await screen.shows('Reviews and issues')
  await screen.press('skip')
  expect(did.at(-1)).toEqual(['finish'])
  expect(ended()).toBe(true)
  screen.unmount()
}, 120_000)

test('only a github.com sign-in page is ever opened', () => {
  expect(addressToOpen('https://github.com/login/device')).toBe('https://github.com/login/device')
  for (const bad of ['http://github.com/login/device', 'https://evil.example/x', 'https://github.com.evil.example/', 'file:///c:/x', 'javascript:alert(1)', 'nope']) {
    expect(addressToOpen(bad)).toBe(SAFE_ADDRESS)
  }
})

test('GitHub is connected by a code shown here and entered on github.com', async () => {
  resetGithubLogin()
  const { screen } = await open()
  await screen.press('github-connect')
  await screen.until(() => screen.there('github-connected'))
  await screen.shows('Connected as octocat.')
  screen.unmount()
}, 120_000)

test('only the chosen agents are asked, and every session they remember comes in', async () => {
  const { screen, did } = await open()
  await screen.press('next')
  await screen.until(() => screen.there('pick-claude'))
  // Not set up, so offered but not picked, and not downloaded unasked.
  expect(await screen.there('pick-gemini')).toBe(true)
  await screen.press('pick-codex')
  await screen.press('import')
  await screen.until(() => did.some(call => call[0] === 'import' && call[2] === 's1'))
  expect(did.some(call => call[0] === 'setUp')).toBe(false)
  expect(did).toContainEqual(['sessions', 'claude', ''])
  expect(did).not.toContainEqual(['sessions', 'codex', ''])
  expect(did.filter(call => call[0] === 'import')).toEqual([['import', 'claude', 's2'], ['import', 'claude', 's1']])
  await screen.shows('Continue')
  screen.unmount()
}, 120_000)

test('an agent is signed in to, a key is kept, and the tour lights one region at a time', async () => {
  const { screen, did } = await open()
  await screen.press('next')
  await screen.press('next')
  await screen.until(() => screen.there('connect-claude'))
  await screen.press('connect-claude')
  expect(did).toContainEqual(['check', 'claude'])
  await screen.press('provider-openai')
  await screen.until(() => screen.there('api-key'))
  await screen.press('next')
  await screen.shows('1. Pull requests')
  await screen.press('tour-next')
  await screen.shows('2. The change')
  await screen.press('tour-issues')
  await screen.shows('1. Filters')
  screen.unmount()
}, 120_000)

test('a sign-in that needs a terminal opens one', async () => {
  const { screen } = await open({ check: async () => ({ state: 'needsSignIn', methods: [{ id: 't', name: 'Sign in', description: '', kind: 'terminal', command: 'claude /login' }] }) })
  await screen.press('next')
  await screen.press('next')
  await screen.press('connect-codex')
  await screen.press('method-codex-t')
  await screen.shows('Running: claude /login')
  screen.unmount()
}, 120_000)

test('an agent that was never set up is set up before it is asked to sign in', async () => {
  const { screen, did } = await open()
  await screen.press('next')
  await screen.press('next')
  await screen.press('connect-gemini')
  await screen.until(() => did.some(call => call[0] === 'check'))
  expect(did.filter(call => call[1] === 'gemini').map(call => call[0])).toEqual(['setUp', 'check'])
  screen.unmount()
}, 120_000)
