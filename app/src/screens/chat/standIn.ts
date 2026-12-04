// For tests: a conversation that only writes down what it is asked.
import type { Calls } from './store'

export function standIn() {
  const asked: unknown[][] = []
  const chat: Calls = {
    items: () => [],
    controls: () => ({ mode: 'ask', sandbox: 'workspace-write', team: null }),
    send: message => void asked.push(['send', message]),
    cancel: () => void asked.push(['cancel']),
    answer: () => true,
    setMode: mode => void asked.push(['setMode', mode]),
    setSandbox: mode => void asked.push(['setSandbox', mode]),
    lookUpModels: () => void asked.push(['lookUpModels']),
    models: () => [{ provider: 'demo', id: 'small', name: 'Small model', contextWindow: 8000, tools: true }],
    selectModel: (provider, id) => void asked.push(['selectModel', provider, id]),
    suggest: async text => (text === '/pl' ? [{ group: 'Commands', label: '/plan', detail: 'Plan first', text: '', cursor: 0, command: '/plan' }] : []),
    command: name => (asked.push(['command', name]), null),
    undoLastRun: () => void asked.push(['undoLastRun']),
    signedIn: name => void asked.push(['signedIn', name]),
    rewind: index => void asked.push(['rewind', index]),
    planReady: () => false,
    approvePlan: thinking => void asked.push(['approvePlan', thinking]),
  }
  return { chat, asked }
}
