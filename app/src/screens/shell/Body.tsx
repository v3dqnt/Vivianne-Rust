// The page that shows. A page that holds something for a folder is made again when the folder changes.
import { useState } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import { copyText, linearIssues, pairing, repository, suggestMessage, trace, usage, watchPairing } from '../../bridge'
import { Text } from '../../ui/text'
import { Changes } from '../changes/Changes'
import { Chat } from '../chat/Chat'
import type { ExploreCalls } from '../explore/Explore'
import { Git } from '../git/Git'
import { Home } from '../home/Home'
import { Inbox } from '../inbox/Inbox'
import { Issues } from '../issues/Issues'
import { Pair } from '../pair/Pair'
import { TracePanel } from '../panels/TracePanel'
import { Reviews } from '../reviews/Reviews'
import { Usage } from '../usage/Usage'
import type { Shell } from './useShell'
import { fill } from '../../ui/layout'

function FolderReviews({ folder, at, shell }: { folder: string; at?: number; shell: Shell }) {
  const [repo] = useState(() => repository(folder))
  return <Reviews repository={repo} at={at} keep={folder} deliver={async (thread, text) => {
    await shell.session.app.handOver(thread, text)
    shell.openThread(thread, true)
  }} />
}

function FolderIssues({ folder }: { folder: string }) {
  const [repo] = useState(() => repository(folder))
  return <Issues repository={repo} linear={linearIssues} keep={folder} />
}

function FolderGit({ folder }: { folder: string }) {
  const [repo] = useState(() => repository(folder))
  return <Git repository={repo} suggest={(base, branch) => suggestMessage(folder, true, base, branch)} />
}

function FolderPair({ folder, link, onBack, shared }: { folder: string; link?: string; onBack: () => void; shared?: ExploreCalls }) {
  const [calls] = useState(() => pairing(folder))
  return <Pair calls={calls} watch={watchPairing} copy={copyText} onBack={onBack} link={link} people={shared} />
}

export function Body({ shell, shared, onSettings }: { shell: Shell; shared?: ExploreCalls; onSettings?: () => void }) {
  const { page, sidebar } = shell
  const renderer = useGpuixRequired()
  const folder = sidebar?.workspace
  if (page.name === 'thread') {
    const thread = shell.session.thread(page.id)
    const place = sidebar && {
      name: sidebar.name,
      path: sidebar.workspace,
      folders: sidebar.folders,
      pick: shell.switchProject,
      add: () => void renderer.promptForPaths?.({ files: false, directories: true, prompt: 'Add' }).then(paths => paths?.[0] && shell.switchProject(paths[0]), error => shell.report(String(error?.message ?? error))),
      git: () => shell.go({ name: 'git' }),
    }
    return thread ? <Chat key={page.id} store={thread} folder={folder} project={sidebar?.name} place={place ?? undefined} onNewThread={shell.newThread} onSettings={onSettings} /> : <Text tone="subtle">This thread is not open.</Text>
  }
  if (page.name === 'trace') {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
        <TracePanel key={page.id} thread={page.id} open={trace} />
      </div>
    )
  }
  if (page.name === 'inbox') return <Inbox />
  if (page.name === 'usage') return <Usage calls={usage} />
  if (!sidebar || !folder) return <Text tone="subtle">Reading…</Text>
  if (page.name === 'home' || page.name === 'explore') {
    const tab = page.name === 'explore' ? 'discover' : page.tab
    return <Home key={`${tab ?? ''} ${page.project ?? ''}`} sidebar={sidebar} shared={shared} at={page.project} tab={tab} onNewThread={shell.newThread} onOpenThread={shell.openThread} onProject={shell.showFolder} onAddProject={() => void renderer.promptForPaths?.({ files: false, directories: true, prompt: 'Add' }).then(paths => paths?.[0] && shell.switchProject(paths[0]), error => shell.report(String(error?.message ?? error)))} />
  }
  if (page.name === 'changes') return <Changes key={folder} root={folder} onOpenPull={pull => shell.go({ name: 'reviews', pull })} />
  if (page.name === 'reviews') return <FolderReviews key={folder} folder={folder} at={page.pull} shell={shell} />
  if (page.name === 'issues') return <FolderIssues key={folder} folder={folder} />
  if (page.name === 'git') return <FolderGit key={folder} folder={folder} />
  return <FolderPair key={folder} folder={folder} link={page.name === 'pair' ? page.link : undefined} onBack={shell.back} shared={shared} />
}
