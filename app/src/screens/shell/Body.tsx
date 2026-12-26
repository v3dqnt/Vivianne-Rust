// The page that shows. A page that holds something for a folder is made again when the folder changes.
import { useState } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import { copyText, developer, linearIssues, pairing, repository, suggestMessage, trace, usage, watchPairing } from '../../bridge'
import type { Sender } from '../../ui/send'
import { Text } from '../../ui/text'
import { Changes } from '../changes/Changes'
import { Chat } from '../chat/Chat'
import type { ExploreCalls } from '../explore/Explore'
import { Git } from '../git/Git'
import { GitTabs } from '../git/GitTabs'
import { History, historyFor } from '../git/history/History'
import { Home } from '../home/Home'
import { Inbox } from '../inbox/Inbox'
import { Apps } from '../apps/Apps'
import { Issues } from '../issues/Issues'
import { Pair } from '../pair/Pair'
import { TracePanel } from '../panels/TracePanel'
import { Reviews } from '../reviews/Reviews'
import { Superbot } from '../superbot/Superbot'
import { Usage } from '../usage/Usage'
import { gitPage, gitTab, type GitTab } from './page'
import type { Shell } from './useShell'
import { fill } from '../../ui/layout'

/** Where a page can send something for Vivianne: the thread last looked at, if it is still open, or a new one. */
function useSender(shell: Shell): Sender {
  const last = shell.lastThread()
  return {
    current: last && shell.session.thread(last) ? last : null,
    async to(target, text, plan) {
      const { app } = shell.session
      const id = target === 'current' && last ? last : app.newThread()
      if (id !== last && plan) shell.session.thread(id)?.setMode('plan')
      await app.handOver(id, text)
      shell.openThread(id, true)
    },
  }
}

function FolderReviews({ folder, at, shell }: { folder: string; at?: number; shell: Shell }) {
  const [repo] = useState(() => repository(folder))
  const [dev] = useState(() => developer(folder))
  const send = useSender(shell)
  return <Reviews repository={repo} developer={dev} send={send} keys={shell.session.keys} at={at} keep={folder} onOpenIssue={number => shell.go({ name: 'issues', issue: number })} deliver={async (thread, text) => {
    await shell.session.app.handOver(thread, text)
    shell.openThread(thread, true)
  }} />
}

function FolderIssues({ folder, at, shell }: { folder: string; at?: number; shell: Shell }) {
  const [repo] = useState(() => repository(folder))
  const [dev] = useState(() => developer(folder))
  const send = useSender(shell)
  return <Issues repository={repo} developer={dev} send={send} keys={shell.session.keys} linear={linearIssues} keep={folder} at={at} onOpenPull={number => shell.go({ name: 'reviews', pull: number })} />
}

function FolderChanges({ folder, shell }: { folder: string; shell: Shell }) {
  const send = useSender(shell)
  return <Changes root={folder} send={send} keys={shell.session.keys} onOpenPull={pull => shell.go({ name: 'reviews', pull })} />
}

function FolderHistory({ folder, shell }: { folder: string; shell: Shell }) {
  const [store] = useState(() => historyFor(folder))
  const send = useSender(shell)
  return <History store={store} send={send} keys={shell.session.keys} />
}

function FolderGit({ folder, tab }: { folder: string; tab: 'overview' | 'actions' | 'releases' }) {
  const [repo] = useState(() => repository(folder))
  return <Git tab={tab} repository={repo} suggest={(base, branch) => suggestMessage(folder, true, base, branch)} />
}

/** One of Git's tabs, for one folder. */
function GitPage({ tab, folder, shell }: { tab: GitTab; folder: string; shell: Shell }) {
  const { page } = shell
  if (tab === 'history') return <FolderHistory key={folder} folder={folder} shell={shell} />
  if (tab === 'changes') return <FolderChanges key={folder} folder={folder} shell={shell} />
  if (tab === 'reviews') return <FolderReviews key={folder} folder={folder} at={'pull' in page ? page.pull : undefined} shell={shell} />
  if (tab === 'issues') return <FolderIssues key={folder} folder={folder} at={'issue' in page ? page.issue : undefined} shell={shell} />
  return <FolderGit key={folder} folder={folder} tab={tab} />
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
      git: () => shell.go({ name: 'git', git: 'overview' }),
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
  if (page.name === 'apps') return <Apps />
  if (page.name === 'superbot') return <Superbot thread={id => shell.session.thread(id)} onOpenThread={id => shell.openThread(id, true)} onSettings={onSettings} />
  if (page.name === 'usage') return <Usage calls={usage} />
  if (!sidebar || !folder) return <Text tone="subtle">Reading…</Text>
  if (page.name === 'home' || page.name === 'explore') {
    const tab = page.name === 'explore' ? 'discover' : page.tab
    return <Home key={`${tab ?? ''} ${page.project ?? ''}`} sidebar={sidebar} shared={shared} at={page.project} tab={tab} onNewThread={shell.newThread} onOpenThread={shell.openThread} onProject={shell.showFolder} onAddProject={() => void renderer.promptForPaths?.({ files: false, directories: true, prompt: 'Add' }).then(paths => paths?.[0] && shell.switchProject(paths[0]), error => shell.report(String(error?.message ?? error)))} />
  }
  const tab = gitTab(page)
  if (tab) return <GitTabs tab={tab} onPick={next => shell.go(gitPage(next))}><GitPage tab={tab} folder={folder} shell={shell} /></GitTabs>
  return <FolderPair key={folder} folder={folder} link={page.name === 'pair' ? page.link : undefined} onBack={shell.back} shared={shared} />
}
