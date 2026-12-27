// What the walk-through asks of the app. The real ones are the bridge's; a test passes its own.
import { codingAgents, github, onboarding, providers, type GithubDevice, type AgentAuth, type AgentSession, type CodingAgent, type Providers } from '../../bridge'

export interface OnboardingCalls {
  /** Whether the walk-through is over. */
  done: () => boolean
  /** Ends it, finished or skipped: it is not shown again. */
  finish: () => void
  agents: () => Promise<CodingAgent[]>
  sessions: (agent: string, folder: string) => Promise<AgentSession[]>
  importSession: (agent: string, session: AgentSession, folder: string) => Promise<string>
  /** Downloads an agent so that it can be started. */
  setUp: (agent: string) => Promise<void>
  check: (agent: string) => Promise<AgentAuth>
  signIn: (agent: string, method: string) => Promise<AgentAuth>
  providers: () => Promise<Providers>
  saveKey: (provider: string, key: string) => Promise<void>
  github: {
    configured: () => boolean
    account: () => Promise<string | null>
    begin: () => Promise<GithubDevice>
    finish: () => Promise<string>
    cancel: () => void
  }
}

/** The same calls, with what the steps all read asked for once: the agent list (scanning for two dozen agents is the
 * slow part) and the providers. A sign-in or a set-up changes the agents, so it is read again after one. */
export function cached(calls: OnboardingCalls): OnboardingCalls {
  let agents: Promise<CodingAgent[]> | null = null
  let provided: Promise<Providers> | null = null
  const fresh = <T,>(work: Promise<T>): Promise<T> => work.finally(() => void (agents = null))
  return {
    ...calls,
    agents: () => (agents ??= calls.agents().catch(error => ((agents = null), Promise.reject(error)))),
    providers: () => (provided ??= calls.providers().catch(error => ((provided = null), Promise.reject(error)))),
    setUp: id => fresh(calls.setUp(id)),
    check: id => fresh(calls.check(id)),
    signIn: (id, method) => fresh(calls.signIn(id, method)),
    saveKey: async (provider, key) => {
      await calls.saveKey(provider, key)
      provided = null
    },
  }
}

export const realCalls: OnboardingCalls = {
  done: onboarding.done,
  finish: onboarding.finish,
  agents: codingAgents.list,
  sessions: codingAgents.sessions,
  importSession: codingAgents.importSession,
  setUp: codingAgents.setUp,
  check: id => codingAgents.check(id, true),
  signIn: codingAgents.signIn,
  providers: providers.page,
  saveKey: providers.saveKey,
  github,
}
