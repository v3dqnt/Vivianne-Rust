// What can be done with a thread from its row's right click: write it to a file, show its trace, or close it.
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import type { ThreadRow } from '../../bridge'
import type { MenuEntry } from '../../ui/menu'
import type { Shell } from './useShell'

/** Asks the person for a folder; `null` when they close the dialog. */
export type PickFolder = () => Promise<string | null>

/** `name` in `folder`, numbered if a file is already there: the folder dialog cannot ask before writing over one. */
function freePath(folder: string, name: string): string {
  const dot = name.lastIndexOf('.')
  let path = join(folder, name)
  for (let n = 2; existsSync(path); n++) path = join(folder, `${name.slice(0, dot)} (${n})${name.slice(dot)}`)
  return path
}

export function threadMoves(thread: ThreadRow, shell: Shell, pickFolder: PickFolder): MenuEntry[] {
  const { app } = shell.session
  const attempt = async (work: () => void | Promise<void>) => {
    try {
      await work()
    } catch (error) {
      shell.report(error instanceof Error ? error.message : String(error))
    }
  }
  /** The thread's id once it is open and on the page: a thread on disk is read in first. */
  const shown = () => {
    const id = thread.open ? thread.id : app.openSaved(thread.id)
    if (thread.open) app.goTo(id)
    shell.go({ name: 'thread', id })
    return id
  }
  const write = (zip: boolean) => attempt(async () => {
    const id = shown()
    const target = app.exportTarget(id, zip)
    if (!target) return
    const folder = await pickFolder()
    if (folder) await app.export(id, freePath(folder, target.name), zip)
  })
  return [
    { id: 'export-markdown', label: 'Export as Markdown…', onPress: () => void write(false) },
    { id: 'export-zip', label: 'Export with attachments (ZIP)…', onPress: () => void write(true) },
    'separator',
    { id: 'trace', label: 'Show trace', onPress: () => void attempt(() => shell.go({ name: 'trace', id: shown() })) },
    ...(thread.open ? [{ id: 'close-chat', label: 'Close this chat', onPress: () => shell.closeThread(thread.id) }] : []),
  ]
}
