// What the open thread's own menu does: write it to a file, or show its trace.
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { IconButton } from '../../ui/button'
import { Menu } from '../../ui/menu'
import type { Session } from './session'

/** Asks the person for a folder; `null` when they close the dialog. */
export type PickFolder = () => Promise<string | null>

/** `name` in `folder`, numbered if a file is already there: the folder dialog cannot ask before writing over one. */
function freePath(folder: string, name: string): string {
  const dot = name.lastIndexOf('.')
  let path = join(folder, name)
  for (let n = 2; existsSync(path); n++) path = join(folder, `${name.slice(0, dot)} (${n})${name.slice(dot)}`)
  return path
}

export function ConversationMenu({ thread, session, pickFolder, onTrace, onProblem }: {
  thread: string
  session: Session
  pickFolder: PickFolder
  onTrace: () => void
  onProblem: (problem: string) => void
}) {
  const write = async (zip: boolean) => {
    try {
      const target = session.app.exportTarget(thread, zip)
      if (!target) return
      const folder = await pickFolder()
      if (folder) await session.app.export(thread, freePath(folder, target.name), zip)
    } catch (error) {
      onProblem(error instanceof Error ? error.message : String(error))
    }
  }
  return (
    <Menu
      entries={[
        { id: 'export-markdown', label: 'Export as Markdown…', onPress: () => void write(false) },
        { id: 'export-zip', label: 'Export with attachments (ZIP)…', onPress: () => void write(true) },
        'separator',
        { id: 'trace', label: 'Show trace', onPress: onTrace },
      ]}
      trigger={press => <IconButton testId="conversation-menu" icon="more" label="This conversation" onPress={press} />}
    />
  )
}
