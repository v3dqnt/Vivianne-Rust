// What the live voice can do besides asking the agent: change the thread's model, mode and reasoning, and use helpers.
// The names and arguments are checked in Rust (`crates/voice/src/tools.rs`, which also holds back what needs the
// person's own words); this carries them out and says what really happened, so the voice never claims a change that
// did not take place.
import type { ModelChoice, Thinking } from '../../bridge'
import { summarize, type createCallLog } from './callLog'
import type { ThreadStore } from './store'

/** The advisor and council settings, which are not part of a thread. */
export interface Helpers {
  setAdvisor(name: string | null): Promise<string>
  changeCouncil(action: 'add' | 'remove', name: string): Promise<string>
}

export interface Tools {
  run(name: string, args: Record<string, unknown>): Promise<string>
  /** Reports what finished later, once the agent has answered. */
  onReport: (text: string) => void
}

const norm = (text: string) => text.toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim()

/** The one model whose name or id says what was asked for; `null` when none or several do. */
export function findModel(models: ModelChoice[], said: string): ModelChoice | null {
  const want = norm(said)
  if (!want) return null
  const exact = models.filter(m => norm(m.name) === want || norm(m.id) === want)
  if (exact.length === 1) return exact[0]!
  const words = want.split(' ')
  const hits = models.filter(m => words.every(word => norm(`${m.name} ${m.id}`).includes(word)))
  return hits.length === 1 ? hits[0]! : null
}

const MAX_RESULT = 6_000

export function createTools(store: ThreadStore, helpers: Helpers | null, report: (text: string) => void, log?: ReturnType<typeof createCallLog>): Tools {
  let last = 'Nothing has been asked yet.'
  let working: string | null = null
  const say = (text: string) => text
  const now = () => {
    const s = store.snapshot()
    const waiting = s.items.filter(item => (item.kind === 'approval' && item.value.answer === null) || (item.kind === 'question' && item.value.answer === null)).length
    return `Model: ${s.model ?? 'unknown'}. Mode: ${s.controls.mode}. Reasoning: ${s.thinking}. Teamwork: ${s.controls.team === null ? 'not available' : s.controls.team ? 'on' : 'off'}. ${s.running ? `Working on: ${working ?? 'something'}.` : 'Idle.'}${waiting ? ` ${waiting} thing(s) wait for the person on screen.` : ''}`
  }

  async function run(name: string, args: Record<string, unknown>): Promise<string> {
    const at = log?.task(name, summarize(args))
    const text = await act(name, args, at)
    // A task handed to the agent has its result when the agent is done; the others have theirs now.
    if (at !== undefined && name !== 'ask_vivianne') log?.result(at, text)
    return text
  }

  async function act(name: string, args: Record<string, unknown>, at: number | undefined): Promise<string> {
    const s = store.snapshot()
    if ((name === 'list_models' || name === 'set_model') && store.models().length === 0) {
      store.lookUp()
      await new Promise(resolve => setTimeout(resolve, 1_500))
    }
    switch (name) {
      case 'ask_vivianne': {
        const task = String(args.task)
        const helpersAsked = Array.isArray(args.helpers) ? (args.helpers as string[]) : []
        const extra = helpersAsked.length ? ` (The person asked for: ${helpersAsked.map(h => ({ subagents: 'subagents to split the work', advisor: 'the advisor to be consulted', council: 'the council to review the finished work' })[h] ?? h).join(', ')}.)` : ''
        working = task
        void store.ask(task + extra).then(reply => {
          working = null
          last = reply
          if (at !== undefined) log?.result(at, reply)
          report(`Vivianne finished "${task.slice(0, 120)}". Result: ${reply.slice(0, MAX_RESULT)}`)
        })
        return s.running ? 'Started. It waits for the work already under way and will run after it. Say so in a few words; you will be told when it is done, or call vivianne_status.' : 'Started. Say so in a few words; you will be told when it is done, or call vivianne_status.'
      }
      case 'vivianne_status':
        return `${now()} Last result: ${last.slice(0, MAX_RESULT)}`
      case 'list_models':
        return store.models().map(m => m.name).slice(0, 40).join('; ') || 'No models are listed yet.'
      case 'set_model': {
        const found = findModel(store.models(), String(args.name))
        if (!found) return `Not changed: no single model matches "${String(args.name)}". Models: ${store.models().map(m => m.name).slice(0, 12).join('; ')}.`
        store.selectModel(found.provider, found.id)
        await new Promise(resolve => setTimeout(resolve, 400))
        const after = store.snapshot()
        return after.model === found.id ? say(`Changed. The model is now ${found.name}.`) : `Not changed: the model is still ${after.model ?? 'unknown'}. ${after.running ? 'Vivianne is working; models change when it is idle.' : (after.problem ?? '')}`
      }
      case 'set_mode': {
        store.setMode(args.mode as 'ask' | 'auto' | 'plan')
        await new Promise(resolve => setTimeout(resolve, 100))
        const mode = store.snapshot().controls.mode
        return mode === args.mode ? `Changed. The mode is now ${mode}.` : `Not changed: the mode is ${mode}.`
      }
      case 'set_reasoning':
        store.setThinking(args.level as Thinking)
        return `Changed. Reasoning is now ${store.snapshot().thinking}.`
      case 'set_teamwork': {
        if (s.controls.team === null) return 'Not available with this model.'
        if (s.controls.team !== args.on) store.toggleTeam()
        await new Promise(resolve => setTimeout(resolve, 100))
        const after = store.snapshot()
        return after.asking === 'team_off' ? 'Not changed: turning teamwork off needs the person to confirm on screen.' : `Teamwork is now ${after.controls.team ? 'on' : 'off'}.`
      }
      case 'set_advisor':
        if (!helpers) return 'Not available.'
        return helpers.setAdvisor(String(args.name).toLowerCase() === 'none' ? null : String(args.name))
      case 'change_council':
        if (!helpers) return 'Not available.'
        return helpers.changeCouncil(args.action as 'add' | 'remove', String(args.name))
      case 'approve_plan':
        if (!store.planReady()) return 'Not approved: there is no finished plan waiting.'
        store.approvePlan()
        return 'Approved. Vivianne is carrying out the plan.'
      case 'stop_vivianne':
        store.stop()
        return 'Stopped.'
      default:
        return `Unknown tool ${name}.`
    }
  }

  return { run, onReport: report }
}
