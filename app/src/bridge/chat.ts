// Starting the add-on, conversations, the app with its threads, and other machines.
import type { AppUpdate, ExportTarget, Sidebar, ThreadRow } from './types/app'
import type { Machine } from './types/machines'
import type { BackgroundWork } from './types/panels'
import type { AgentModels, AskAnswer, Asked, AttachedFile, CallRecord, Taken, ChatUpdate, Choices, Controls, Item, Mode, ModelChoice, ReplyPart, Sent, Shown, Step, Suggestion, Thinking, UndoKind, UndoPlan } from './types/chat'
import { native, type NativeChat } from './native'

export const start = native.start
export const shutdown = native.shutdown
/** Has notifications follow which window is in front. For the app, never for tests. */
export const watchWindow = native.watchWindow
export const showWindow = native.showWindow
export const recordCrash = native.recordCrash

export const shownMessage = (text: string, revealed: boolean): Shown => JSON.parse(native.shownMessage(text, revealed))

export const replyParts = (reply: string): ReplyPart[] => JSON.parse(native.replyParts(reply))

export const composerChoices = async (): Promise<Choices> => JSON.parse(await native.composerChoices())
export const attachedFiles = async (paths: string[]): Promise<AttachedFile[]> => JSON.parse(await native.attachedFiles(paths))

export function openChat(workspace: string, onUpdates: (batch: ChatUpdate[]) => void) {
  return chatCalls(native.openChat(workspace, json => onUpdates(JSON.parse(json))))
}

function chatCalls(chat: NativeChat) {
  return {
    send: (message: Sent): Taken => JSON.parse(chat.send(JSON.stringify(message))),
    sendRaw: (json: string) => chat.send(json),
    cancel: () => chat.cancel(),
    readNow: (id: number): boolean => chat.readNow(id),
    unqueue: (id: number): boolean => chat.unqueue(id),
    answer: (id: string, allow: boolean) => chat.answer(id, allow),
    answerQuestions: (id: string, answer: AskAnswer): string | null => chat.answerQuestions(id, JSON.stringify(answer)),
    items: (): Item[] => JSON.parse(chat.items()),
    open: (thread: string) => chat.open(thread),
    controls: (): Controls => JSON.parse(chat.controls()),
    choices: composerChoices,
    attached: attachedFiles,
    forgetMemory: async (id: string): Promise<string> => JSON.parse(await chat.forgetMemory(id)),
    agentModels: async (): Promise<AgentModels | null> => JSON.parse(await chat.agentModels()),
    setAgentModel: (id: string) => chat.setAgentModel(id),
    setMode: (mode: Mode) => chat.setMode(mode),
    setSandbox: (mode: string) => chat.setSandbox(mode),
    setTeam: (on: boolean) => chat.setTeam(on),
    teamOffNeedsOk: () => chat.teamOffNeedsOk(),
    planReady: () => chat.planReady(),
    leavePlan: () => chat.leavePlan(),
    saveCall: (call: CallRecord): CallRecord => JSON.parse(chat.saveCall(JSON.stringify(call))),
    approvePlan: (thinking: Thinking) => chat.approvePlan(thinking),
    lookUpModels: () => chat.lookUpModels(),
    models: (): ModelChoice[] => JSON.parse(chat.models()),
    selectModel: (provider: string, id: string, agentModel?: string) => chat.selectModel(provider, id, agentModel),
    suggest: async (text: string, cursor: number): Promise<Suggestion[]> =>
      JSON.parse(await chat.suggest(text, cursor)),
    command: (name: string): Asked | null => JSON.parse(chat.command(name)),
    runAutomation: (name: string, prompt: string, steps: Step[], thinking: Thinking) =>
      chat.runAutomation(name, prompt, JSON.stringify(steps), thinking),
    runScheduled: (name: string, message: string, isNew: boolean, thinking: Thinking) =>
      chat.runScheduled(name, message, isNew, thinking),
    offerResume: () => chat.offerResume(),
    // The sign-in a `sign_in` update asked for was run in a terminal and worked.
    signedIn: (name: string) => chat.signedIn(name),
    undoLastRun: () => chat.undoLastRun(),
    // Background work and the newest run. Ask on a timer while the chat shows.
    work: (): BackgroundWork | null => JSON.parse(chat.work()),
    jobOutput: (id: string): string => chat.jobOutput(id),
    stopJob: (id: string) => chat.stopJob(id),
    stopSubagent: (id: string) => chat.stopSubagent(id),
    rewind: (index: number) => chat.rewind(index),
    // The box between launches: what is typed and the thinking level are kept; the mode and model are kept by Rust.
    rememberComposer: (draft: string, thinking: Thinking, chose: boolean) => chat.rememberComposer(draft, thinking, chose),
    restoreComposer: (): { draft: string; thinking: Thinking | null } => JSON.parse(chat.restoreComposer()),
    // What undoing the newest run, or going back to a message, would do. Nothing is written until `undoApply`.
    undoPreview: async (kind: UndoKind, index = 0): Promise<UndoPlan> => JSON.parse(await chat.undoPreview(kind, index)),
    undoDiff: (kind: UndoKind, index: number, path: string): Promise<string> => chat.undoDiff(kind, index, path),
    undoApply: (kind: UndoKind, index: number, paths: string[], cut: boolean) => chat.undoApply(kind, index, paths, cut),
    messageText: (index: number) => chat.messageText(index),
    refreshFigures: () => chat.refreshFigures(),
    setFocused: (focused: boolean) => chat.setFocused(focused),
  }
}

export function openApp(workspace: string, onUpdates: (batch: AppUpdate[]) => void) {
  const app = native.openApp(workspace, json => onUpdates(JSON.parse(json)))
  return {
    start: () => app.start(),
    workspace: () => app.workspace(),
    newThread: () => app.newThread(),
    // At launch: the unsent thread whose draft was left, or a new one.
    firstThread: () => app.firstThread(),
    openSaved: (id: string) => app.openSaved(id),
    thread: (id: string) => {
      const chat = app.thread(id)
      return chat ? chatCalls(chat) : null
    },
    listen: (id: string, onChat: (batch: ChatUpdate[]) => void) =>
      app.listen(id, json => onChat(JSON.parse(json))),
    close: (id: string) => app.close(id),
    browse: (folder: string) => app.browse(folder),
    switchProject: (folder: string, leaving?: string) => app.switchProject(folder, leaving),
    goTo: (id: string) => app.goTo(id),
    handOver: async (id: string, text: string) => void (await app.handOver(id, text)),
    offerResumable: (): string[] => JSON.parse(app.offerResumable()),
    sidebar: async (): Promise<Sidebar> => JSON.parse(await app.sidebar()),
    threadRows: async (): Promise<ThreadRow[]> => JSON.parse(await app.threadRows()),
    setBanner: (picture: string | null) => app.setBanner(picture),
    exportTarget: (id: string, zip: boolean): ExportTarget | null => JSON.parse(app.exportTarget(id, zip)),
    export: async (id: string, path: string, zip: boolean) => {
      await app.export(id, path, zip)
    },
  }
}

/** What a thread's row says on hover: where it came from and how much of it there is. */
export interface ThreadInfo {
  origin: string
  provider: string
  model: string
  mode: string
  turns: number
  updatedAt: number
  workspace: string
}

export const threadInfo = (id: string): ThreadInfo | null => {
  const raw = native.threadInfo(id)
  return raw ? JSON.parse(raw) : null
}

export const machines = {
  list: (): Machine[] => JSON.parse(native.machinesList()),
  onScreen: native.machinesOnScreen,
  run: native.machineRun,
  answer: native.machineAnswer,
  openPane: native.machineOpenPane,
  type: native.machineType,
  closePane: native.machineClosePane,
}

/** Brings in other agents' sessions for this folder, when the setting allows; how many threads it made. */
export const autoImport = async (workspace: string): Promise<number> => Number(await native.autoImport(workspace))
