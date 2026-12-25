// For tests: a conversation that only writes down what it is asked.
import type { AgentModels, Taken } from '../../bridge'
import type { Calls } from './store'

const choice = (value: string, label: string, hint: string, refused = false) => ({ value, label, hint, refused })

export function standIn() {
  const asked: unknown[][] = []
  /** What was kept of the message box, apart from `asked`, which holds what the person did. */
  const kept: unknown[][] = []
  /** Whether turning teamwork off is to be asked about, as it is once the model has been asked anything. */
  const team = { askFirst: false }
  /** A coding agent's own models, when one answers. */
  const agent: { models: AgentModels | null } = { models: null }
  /** How much of the next message is taken. */
  const taken: { next: Taken } = { next: 'all' }
  const chat: Calls = {
    items: () => [],
    controls: () => ({ mode: 'ask', sandbox: 'workspace-write', team: null }),
    send: message => (asked.push(['send', message]), taken.next),
    cancel: () => void asked.push(['cancel']),
    readNow: id => (asked.push(['readNow', id]), true),
    unqueue: id => (asked.push(['unqueue', id]), true),
    answer: (id, allow) => (asked.push(['answer', id, allow]), true),
    answerQuestions: (id, answer) => (asked.push(['answerQuestions', id, answer]), null),
    setMode: mode => void asked.push(['setMode', mode]),
    setSandbox: mode => void asked.push(['setSandbox', mode]),
    setTeam: on => void asked.push(['setTeam', on]),
    teamOffNeedsOk: () => team.askFirst,
    lookUpModels: () => void asked.push(['lookUpModels']),
    models: () => [
      { provider: 'demo', id: 'small', name: 'Small model', contextWindow: 8000, tools: true },
      { provider: 'other', id: 'big', name: 'Big model', contextWindow: 200_000, tools: true },
    ],
    selectModel: (provider, id, agentModel) => void asked.push(agentModel ? ['selectModel', provider, id, agentModel] : ['selectModel', provider, id]),
    suggest: async text => (text === '/pl' ? [{ group: 'Commands', label: '/plan', detail: 'Plan first', text: '', cursor: 0, command: '/plan' }] : []),
    command: name => (asked.push(['command', name]), null),
    undoLastRun: () => void asked.push(['undoLastRun']),
    signedIn: name => void asked.push(['signedIn', name]),
    rewind: index => void asked.push(['rewind', index]),
    undoPreview: async kind => ({
      kind,
      files: [
        { path: 'src/main.rs', action: 'restore', changes: 2, lines_now: 40, lines_back: 31, blocked: null },
        { path: 'src/new.rs', action: 'remove', changes: 1, lines_now: 12, lines_back: 0, blocked: null },
        { path: 'notes.md', action: 'restore', changes: 1, lines_now: 5, lines_back: 3, blocked: 'The file changed after this moment, so undoing it would lose that.' },
      ],
      cut: kind === 'rewind' ? [{ who: 'you', text: 'delete it all' }, { who: 'agent', text: 'Done, it is gone.' }] : [],
      problem: null,
    }),
    undoDiff: async (_kind, _index, path) => `--- a/${path}
+++ b/${path}
@@ -1 +1 @@
-old
+new`,
    undoApply: (kind, index, paths, cut) => void asked.push(['undoApply', kind, index, paths, cut]),
    planReady: () => false,
    approvePlan: thinking => void asked.push(['approvePlan', thinking]),
    leavePlan: () => void asked.push(['leavePlan']),
    saveCall: call => (asked.push(['saveCall', call]), call),
    agentModels: async () => agent.models,
    rememberComposer: (draft, thinking, chose) => void kept.push(['rememberComposer', draft, thinking, chose]),
    restoreComposer: () => ({ draft: '', thinking: null }),
    forgetMemory: async id => (asked.push(['forgetMemory', id]), 'forgotten'),
    setAgentModel: id => void asked.push(['setAgentModel', id]),
    // Anything ending in `folder` stands for a folder.
    attached: async paths => paths.filter(path => !path.endsWith('folder')).map(path => ({ path, name: path.split('/').pop()!, size: '12 KB' })),
    choices: async () => ({
      modes: [choice('ask', 'Ask for approval', 'You approve each change.'), choice('auto', 'Auto', 'Acts without asking.'), choice('plan', 'Plan', 'Changes nothing.')],
      access: [choice('read-only', 'Read Only', 'May write nothing.'), choice('workspace-write', 'Workspace Write', 'May write in the project.', true), choice('danger-full-access', 'Full access', 'May write anywhere.')],
    }),
  }
  return { chat, asked, kept, team, agent, taken }
}
