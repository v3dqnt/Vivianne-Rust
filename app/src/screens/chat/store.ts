// One open thread as the screen sees it. Rust sends what changed; this keeps it, so a thread that is not on screen
// misses nothing.
import type { openApp, QueuedMessage, AgentModels, AskAnswer, Asked, Taken, AttachedFile, CallRecord, ChatUpdate, Choices, Controls, Figures, Item, ModelChoice, Suggestion, Thinking } from '../../bridge'
import { createState } from '../../ui/state'
import { DEBUG_COMMAND, debugItems } from './debugThread'

type Bridged = NonNullable<ReturnType<ReturnType<typeof openApp>['thread']>>

/** What a thread's screen asks of the conversation. */
/** How long a message said for a voice may wait for its run to begin. */
const ASK_STARTS = 10_000

export type Calls = Pick<
  Bridged,
  'items' | 'controls' | 'send' | 'cancel' | 'readNow' | 'unqueue' | 'answer' | 'answerQuestions' | 'setMode' | 'setSandbox' | 'setTeam' | 'teamOffNeedsOk' | 'lookUpModels' | 'models' | 'selectModel' | 'suggest' | 'command' | 'undoLastRun' | 'signedIn' | 'rewind' | 'undoPreview' | 'undoDiff' | 'undoApply' | 'planReady' | 'approvePlan' | 'leavePlan' | 'saveCall' | 'choices' | 'attached' | 'agentModels' | 'setAgentModel' | 'forgetMemory' | 'rememberComposer' | 'restoreComposer'
>

export interface CardState {
  /** Which option is the recommended one now. */
  selected: number
  open: boolean
  accepted: boolean
}

const FRESH: CardState = { selected: 0, open: false, accepted: false }

export interface ThreadState {
  items: Item[]
  running: boolean
  /** When the run that is working was first seen to. */
  since: number | null
  /** The model is being asked again: which try, of how many. */
  retry: [number, number] | null
  controls: Controls
  /** What the approval mode and file access can be set to; `null` until it is known. */
  choices: Choices | null
  model: string | null
  /** The provider of that model, when the host said. */
  provider: string | null
  /** A coding agent's own models, while one answers the thread. */
  agent: AgentModels | null
  thinking: Thinking
  /** What is in the message box. */
  draft: string
  /** What was said during the turn, waiting for it to end. */
  queued: QueuedMessage[]
  /** The files that go with the next message. */
  attachments: string[]
  /** The name and size of each file ever attached here, by its path. */
  files: Record<string, AttachedFile>
  /** The passages the next message replies to. */
  quotes: string[]
  /** The messages whose masked credential is being shown. */
  revealed: number[]
  /** The folded parts of the transcript the person has flipped. */
  flipped: string[]
  /** What was done with each recommendation card, by its id. */
  cards: Record<string, CardState>
  /** What `@` or `/` offers for what is typed, and which one Enter takes. */
  offered: Suggestion[]
  at: number
  /** The model box, while it is open. */
  picker: { choices: ModelChoice[] } | null
  figures: Figures | null
  undoable: boolean
  signIn: { agent: string; name: string; command: string } | null
  /** The question that is open. */
  asking: 'undo' | 'full_access' | 'rewind' | 'team_off' | null
  /** The message that going back was asked for. */
  back: number
  /** Goes up each time the caret is to be put in the message box. */
  focus: number
  problem: string | null
  /** What the agent's own checks told it lately, shown as toasts until they time out or are closed. */
  nudges: Nudge[]
}

export interface Nudge {
  id: number
  from: string
  text: string
}

/** How long a nudge toast stays up. */
const NUDGE_SHOWN = 10_000
let nudgeIds = 0

/** How long typing rests before the box is kept for the next launch. */
const KEEP_AFTER = 400

/** How often, and for how long, the model box looks for the providers' answers. */
const LOOK = 300
const LOOKS = 100

/** `front` is called when the thread asks to be looked at, as after a click on its notification. */
export function createThreadStore(chat: Calls, copy: (text: string) => Promise<void>, front?: () => void) {
  const state = createState<ThreadState>({
    items: chat.items(), running: false, since: null, retry: null, controls: chat.controls(), choices: null, model: null, provider: null, thinking: 'medium', draft: '', agent: null, queued: [], attachments: [], files: {}, quotes: [], revealed: [], flipped: [], cards: {}, back: 0, focus: 0,
    offered: [], at: 0, picker: null, figures: null, undoable: false, signIn: null, asking: null, problem: null, nudges: [],
  })
  const { get, change } = state
  let typed = 0
  let looking: ReturnType<typeof setInterval> | null = null
  let keeping: ReturnType<typeof setTimeout> | null = null
  let chose = false

  /** Keeps the box (text and thinking level) now. A failure to keep it never gets in the way of typing. */
  const keepBox = () => {
    if (keeping) clearTimeout(keeping)
    keeping = null
    try {
      chat.rememberComposer(get().draft, get().thinking, chose)
    } catch {
      // nothing to do: the box is only kept for the next launch
    }
  }
  const keepBoxSoon = () => {
    if (keeping) clearTimeout(keeping)
    keeping = setTimeout(keepBox, KEEP_AFTER)
  }

  // What was left in the box last time: only put back into an empty box, so nothing typed since is lost.
  try {
    const left = chat.restoreComposer()
    const next: Partial<ThreadState> = {}
    if (left.draft && !get().draft) next.draft = left.draft
    if (left.thinking) {
      next.thinking = left.thinking
      chose = true
    }
    if (Object.keys(next).length) change(next)
  } catch {
    // an unreadable saved box is the same as none
  }

  const attempt = (work: () => void) => {
    try {
      change({ problem: null })
      work()
      return true
    } catch (error) {
      change({ problem: error instanceof Error ? error.message : String(error) })
      return false
    }
  }

  const put = (text: string) =>
    void copy(text).catch(error => change({ problem: error instanceof Error ? error.message : String(error) }))

  void chat.choices().then(
    choices => change({ choices }),
    error => change({ problem: error instanceof Error ? error.message : String(error) }),
  )

  const readAgent = () =>
    void chat.agentModels().then(
      agent => change({ agent }),
      error => change({ problem: error instanceof Error ? error.message : String(error) }),
    )
  readAgent()

  /** The stream starts at the thread's first update, so it rebuilds the transcript on top of nothing it repeats. */
  function apply(batch: ChatUpdate[]) {
    let items = get().items
    const next: Partial<ThreadState> = {}
    for (const update of batch) {
      if (update.kind === 'reset') items = update.value
      else if (update.kind === 'appended') items = [...items, update.value]
      else if (update.kind === 'updated') items = items.map((item, index) => (index === update.value.index ? update.value.item : item))
      else if (update.kind === 'running') {
        next.running = update.value
        next.since = update.value ? (get().since ?? Date.now()) : null
        next.retry = null
      } else if (update.kind === 'retry') next.retry = update.value
      else if (update.kind === 'controls') next.controls = update.value
      else if (update.kind === 'model') Object.assign(next, { model: update.value.model, provider: update.value.provider })
      else if (update.kind === 'draft') next.draft = update.value
      else if (update.kind === 'copy') put(update.value)
      else if (update.kind === 'figures') next.figures = update.value
      else if (update.kind === 'changes') next.undoable = update.value.undoable
      else if (update.kind === 'sign_in') next.signIn = update.value
      else if (update.kind === 'front') front?.()
      else if (update.kind === 'queue') next.queued = update.value
      else if (update.kind === 'nudge') {
        const id = ++nudgeIds
        next.nudges = [...(next.nudges ?? get().nudges), { id, ...update.value }].slice(-3)
        setTimeout(() => change({ nudges: get().nudges.filter(n => n.id !== id) }), NUDGE_SHOWN)
      }
    }
    change({ ...next, items })
    // The agent lists its models when it starts, so they are read again once a run ends.
    if (batch.some(update => update.kind === 'model' || (update.kind === 'running' && !update.value))) readAgent()
  }

  /** Looks again for what `@` or `/` offers. An answer to older text says nothing. */
  async function offer(text: string) {
    const mine = ++typed
    if (!/(^|\s)[@/]\S*$/.test(text)) return change({ offered: [], at: 0 })
    try {
      // The library does not say where the caret is, so what is offered is for the end of the text.
      const found = await chat.suggest(text, text.length)
      const debug = DEBUG_COMMAND.startsWith(text.trim().toLowerCase()) && text.trim().length > 1
      const offered = debug ? [{ group: 'Commands', label: DEBUG_COMMAND, detail: 'Show one of everything the chat draws', text: DEBUG_COMMAND, cursor: DEBUG_COMMAND.length }, ...found] : found
      if (mine === typed) change({ offered, at: 0 })
    } catch (error) {
      if (mine === typed) change({ offered: [], problem: error instanceof Error ? error.message : String(error) })
    }
  }

  function closePicker() {
    if (looking) clearInterval(looking)
    looking = null
    change({ picker: null })
  }

  const card = (id: string) => get().cards[id] ?? FRESH
  const keepCard = (id: string, next: Partial<CardState>) => change({ cards: { ...get().cards, [id]: { ...card(id), ...next } } })

  const send = () => {
    const { draft, attachments, quotes, thinking } = get()
    const text = draft.trim()
    if (!text && attachments.length === 0) return
    // `/ui-debug` fills the thread with one of everything the conversation draws, for looking at the design.
    if (text === DEBUG_COMMAND) return change({ items: debugItems(), draft: '', offered: [], flipped: [], cards: {} })
    let taken = 'nothing' as Taken
    attempt(() => void (taken = chat.send({ text, quotes, attachments, thinking })))
    if (taken === 'all') change({ draft: '', attachments: [], quotes: [], offered: [] })
    // A run that is going takes only the words.
    else if (taken === 'words') change({ draft: '', offered: [] })
    // What was sent is not kept as a draft.
    if (taken === 'all' || taken === 'words') keepBox()
  }

  return {
    apply,
    snapshot: state.snapshot,
    subscribe: state.subscribe,
    setDraft(draft: string) {
      if (draft === get().draft) return
      change({ draft })
      keepBoxSoon()
      void offer(draft)
    },
    move(by: number) {
      const count = get().offered.length
      if (count) change({ at: (get().at + by + count) % count })
    },
    dismiss() {
      typed++
      change({ offered: [], at: 0 })
    },
    /** Takes one of what is offered. What a command leaves for the screen to do comes back. */
    accept(at = get().at): Asked | null {
      const picked = get().offered[at]
      if (!picked) return null
      typed++
      change({ draft: picked.text, offered: [], at: 0 })
      let asked: Asked | null = null
      attempt(() => {
        if (picked.command) asked = chat.command(picked.command)
      })
      const left = asked as Asked | null
      if (left?.kind === 'thinking') change({ thinking: left.value })
      else if (left?.kind === 'confirm_full_access') change({ asking: 'full_access' })
      else if (left?.kind === 'export') change({ problem: 'Exporting a thread is not in this interface yet.' })
      return left
    },
    /** Sends what is typed. It stays in the box if it is refused. */
    send,
    takeOption: (id: string, selected: number) => keepCard(id, { selected, accepted: false }),
    alternatives: (id: string) => keepCard(id, { open: !card(id).open }),
    /** Says `words` for the person, once for each card. */
    acceptCard(id: string, words: string) {
      if (card(id).accepted) return
      keepCard(id, { accepted: true })
      change({ draft: words })
      send()
    },
    stop: () => attempt(() => chat.cancel()),
    /** Shows a problem in the box. */
    fail: (message: string) => change({ problem: message }),
    /** Says `text` to the agent as a message and gives back what it answered to that message once its run ends: how a voice asks for work. A message that waits for a run under way waits for the run after it too. */
    ask(text: string): Promise<string> {
      return new Promise(resolve => {
        const wasRunning = get().running
        const from = get().items.length
        let taken = 'nothing' as Taken
        attempt(() => void (taken = chat.send({ text, quotes: [], attachments: [], thinking: get().thinking })))
        if (taken === 'nothing') return resolve(get().problem ?? 'Vivianne could not take that request.')
        // 0: the run under way must end first; 1: its own run has not begun; 2: it runs.
        let phase = wasRunning && taken === 'words' ? 0 : 1
        const answer = () => {
          const items = get().items.slice(from)
          const last = [...items].reverse().find(item => item.kind === 'assistant')?.value as string | undefined
          const alerts = items.filter(item => item.kind === 'alert').map(item => (item.value as [string, string])[1])
          const waiting = items.some(item => (item.kind === 'approval' && item.value.answer === null) || (item.kind === 'question' && item.value.answer === null))
          const note = waiting ? ' It is waiting for the person to answer a question or approve something on screen.' : ''
          return `${last ?? alerts.at(-1) ?? 'The agent finished without saying anything.'}${note}`
        }
        const off = state.subscribe(() => {
          const running = get().running
          if (phase === 0 && !running) phase = 1
          else if (phase === 1 && running) phase = 2
          else if (phase === 2 && !running) {
            off()
            clearTimeout(giveUp)
            resolve(answer())
          }
        })
        // A run that never starts (the message was refused after being taken) must not leave the voice waiting.
        const giveUp = setTimeout(() => {
          if (phase === 2 || phase === 0) return
          off()
          resolve(answer() || 'The agent did not start on that request.')
        }, ASK_STARTS)
      })
    },
    /** The models that can be picked now. */
    models: (): ModelChoice[] => chat.models(),
    /** Asks the providers for their models; they arrive in `models`. */
    lookUp: () => attempt(() => chat.lookUpModels()),
    /** Says a waiting message to the agent now, instead of when the turn ends. */
    readNow: (id: number) => attempt(() => void chat.readNow(id)),
    /** Takes a waiting message back. */
    unqueue: (id: number) => attempt(() => void chat.unqueue(id)),
    dismissNudge: (id: number) => change({ nudges: get().nudges.filter(n => n.id !== id) }),
    answer: (id: string, allow: boolean) => attempt(() => void chat.answer(id, allow)),
    /** Sends the person's answers to the agent's questions. `null` once taken, else why it was refused. */
    answerQuestions: (id: string, answer: AskAnswer): string | null => chat.answerQuestions(id, answer),
    setMode: (mode: Controls['mode']) => attempt(() => chat.setMode(mode)),
    /** Full access takes the limits away, so it is asked about first. */
    pickAccess(mode: string) {
      if (mode === 'danger-full-access' && get().controls.sandbox !== mode) change({ asking: 'full_access' })
      else attempt(() => chat.setSandbox(mode))
    },
    leavePlan: () => attempt(() => chat.leavePlan()),
    /** Keeps a finished live call in the thread; it shows up as an entry. */
    saveCall: (call: CallRecord) => attempt(() => void chat.saveCall(call)),
    pickAgentModel(id: string) {
      const agent = get().agent
      const picked = agent?.models.find(model => model.id === id)
      if (agent && picked && attempt(() => chat.setAgentModel(id))) change({ agent: { ...agent, current: id, label: picked.name } })
    },
    /** Turning teamwork off is asked about once it would cost tokens. */
    toggleTeam() {
      const on = get().controls.team
      if (on === null) return
      attempt(() => {
        if (on && chat.teamOffNeedsOk()) change({ asking: 'team_off' })
        else chat.setTeam(!on)
      })
    },
    setThinking(thinking: Thinking) {
      change({ thinking })
      chose = true
      keepBox()
    },
    /** Looks at the files first: a folder, or what cannot be read, is not attached. */
    addAttachments(paths: string[]) {
      void chat.attached(paths).then(
        found => change({
          attachments: [...new Set([...get().attachments, ...found.map(file => file.path)])],
          files: { ...get().files, ...Object.fromEntries(found.map(file => [file.path, file])) },
        }),
        error => change({ problem: error instanceof Error ? error.message : String(error) }),
      )
    },
    detach: (path: string) => change({ attachments: get().attachments.filter(other => other !== path) }),
    copy: put,
    quote(text: string) {
      const passage = text.trim()
      const quotes = get().quotes
      change({ quotes: passage && !quotes.includes(passage) ? [...quotes, passage] : quotes, focus: get().focus + 1 })
    },
    /** A plan is finished and nothing is running. */
    planReady: () => chat.planReady(),
    /** Takes back a memory the agent wrote; resolves with what it said. */
    forgetMemory: (id: string) => chat.forgetMemory(id),
    approvePlan: () => attempt(() => chat.approvePlan(get().thinking)),
    keepPlanning: () => change({ draft: 'Change the plan: ', offered: [], focus: get().focus + 1 }),
    unquote: (at: number) => change({ quotes: get().quotes.filter((_, index) => index !== at) }),
    reveal(index: number) {
      const open = get().revealed
      change({ revealed: open.includes(index) ? open.filter(other => other !== index) : [...open, index] })
    },
    /** Opens or closes a folded part of the transcript. */
    unfold(key: string) {
      const flipped = get().flipped
      change({ flipped: flipped.includes(key) ? flipped.filter(other => other !== key) : [...flipped, key] })
    },
    askRewind: (index: number) => change({ asking: 'rewind', back: index }),
    openPicker() {
      if (!attempt(() => chat.lookUpModels())) return
      change({ picker: { choices: chat.models() } })
      let looks = 0
      looking = setInterval(() => {
        const choices = chat.models()
        const known = get().picker?.choices
        if (known && JSON.stringify(known) !== JSON.stringify(choices)) change({ picker: { choices } })
        if (++looks >= LOOKS && looking) clearInterval(looking)
      }, LOOK)
    },
    closePicker,
    /** `agentModel`: for a coding agent, which of its own models to work with. */
    selectModel(provider: string, id: string, agentModel?: string) {
      closePicker()
      attempt(() => chat.selectModel(provider, id, agentModel))
    },
    askUndo: () => change({ asking: 'undo' }),
    /** What undoing the newest run, or going back to the asked message, would do. Nothing is written. */
    previewUndo: () => chat.undoPreview(get().asking === 'rewind' ? 'rewind' : 'run', get().back),
    /** The change one file would lose. */
    undoDiff: (path: string) => chat.undoDiff(get().asking === 'rewind' ? 'rewind' : 'run', get().back, path),
    /** Puts back the chosen files; a rewind also cuts the conversation when `cut`. */
    applyUndo(paths: string[], cut: boolean) {
      const kind = get().asking === 'rewind' ? 'rewind' : 'run'
      change({ asking: null })
      attempt(() => chat.undoApply(kind, get().back, paths, cut))
    },
    /** The old way, for a folder whose edits were not recorded: the newest run's checkpoints, all or nothing. */
    undoFromCheckpoints() {
      change({ asking: null })
      attempt(() => chat.undoLastRun())
    },
    answerQuestion(yes: boolean) {
      const asking = get().asking
      change({ asking: null })
      if (!yes) return
      if (asking === 'undo') attempt(() => chat.undoLastRun())
      else if (asking === 'rewind') attempt(() => chat.rewind(get().back))
      else if (asking === 'full_access') attempt(() => chat.setSandbox('danger-full-access'))
      else if (asking === 'team_off') attempt(() => chat.setTeam(false))
    },
    signedIn() {
      const signIn = get().signIn
      if (signIn && attempt(() => chat.signedIn(signIn.name))) change({ signIn: null })
    },
  }
}

export type ThreadStore = ReturnType<typeof createThreadStore>
