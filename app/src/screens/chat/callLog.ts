// What a live call keeps for the thread: the lines said and the things the voice did. The recording is the host's;
// this is the words around it. Built as the call goes and handed over when it ends.
import type { CallRecord } from '../../bridge'

type Who = CallRecord['lines'][number]['who']

/** The words of a tool's arguments, in a line. */
export function summarize(args: Record<string, unknown>): string {
  const first = Object.values(args).find(value => typeof value === 'string' || typeof value === 'boolean' || typeof value === 'number')
  return first === undefined ? '' : String(first)
}

const stamp = (at: Date) => at.toISOString().slice(0, 16).replace('T', ' ')

export function createCallLog() {
  let lines: CallRecord['lines'] = []
  let tasks: CallRecord['tasks'] = []
  let began = new Date()
  let last: Who | null = null
  return {
    reset() {
      lines = []
      tasks = []
      began = new Date()
      last = null
    },
    /** A piece of speech: it joins the line being said, or begins a new one when the other side spoke. */
    said(who: Who, text: string) {
      if (!text) return
      if (last === who && lines.length > 0) lines[lines.length - 1]!.text += text
      else lines.push({ who, text: text.trimStart() })
      last = who
    },
    /** A tool was used; returns its place, to give its result to. */
    task(name: string, summary: string): number {
      tasks.push({ name, summary, result: null })
      return tasks.length - 1
    },
    result(at: number, text: string) {
      if (tasks[at]) tasks[at]!.result = text
    },
    /** Whether the call has anything worth keeping besides a recording. */
    empty: () => lines.length === 0 && tasks.length === 0,
    /** The call as the thread keeps it. `id` is the recording's name, or one made here when there is none. */
    record(id: string | null, seconds: number): CallRecord {
      return {
        id: id ?? `${began.getTime()}-text`,
        at: stamp(began),
        seconds,
        after_users: 0,
        lines: lines.map(line => ({ ...line, text: line.text.trim() })).filter(line => line.text),
        tasks: [...tasks],
        audio: null,
      }
    },
  }
}
