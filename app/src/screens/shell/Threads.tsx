// This project's threads: the open ones, then the ones on disk.
import { useMemo, useState } from 'react'
import { threadInfo, type Sidebar, type ThreadInfo, type ThreadRow } from '../../bridge'
import { IconButton, Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Menu } from '../../ui/menu'
import { Text, Tip, useTip } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { threadMoves, type PickFolder } from './threadMoves'
import type { Shell } from './useShell'
import { Arrive, Finished, Sliding, useDrawn, useLeaving, THREAD } from './motion'
import { ThreadLine } from './ThreadLine'
import { ThreadMark } from './ThreadMark'
import { PullMark, pullWords, usePull, usePullTone, type Pull } from './PullChip'
import { fill } from '../../ui/layout'

function Note({ children }: { children: string }) {
  return (
    <div style={{ paddingLeft: 8, paddingRight: 8, paddingTop: 4, paddingBottom: 4, flexShrink: 0 }}>
      <Text size="xs" tone="subtle">{children}</Text>
    </div>
  )
}

/** The popover's lines: where the thread came from, then what it ran on and when it last moved. */
export function infoLines(info: ThreadInfo): string[] {
  const when = new Date(info.updatedAt * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })
  return [
    info.origin,
    `${info.provider} · ${info.model}`,
    `${info.turns} message${info.turns === 1 ? '' : 's'} from you · ${info.mode} mode`,
    `Last active ${when}`,
    info.workspace,
  ]
}

/** The same facts laid out: where it came from as the heading, what it ran on under it, and the folder last. */
function Card({ info, pull, testId }: { info: ThreadInfo; pull: Pull | null; testId: string }) {
  const { colors } = useLook()
  const tone = usePullTone(pull ?? { number: 0, state: 'closed', draft: false, url: '', checks: 'none', failing: [] })
  const [origin, ran, said, when, folder] = infoLines(info)
  const rule = <div style={{ height: 1, flexShrink: 0, backgroundColor: colors.hairline }} />
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8, width: 264, paddingLeft: 4, paddingRight: 4, paddingTop: 6, paddingBottom: 6 }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
        <Text testId={testId} size="sm" weight={500}>{origin!}</Text>
        <Text size="xs" tone="muted">{ran!}</Text>
      </div>
      {rule}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
        <Text size="xs" tone="muted">{said!}</Text>
        <Text size="xs" tone="muted">{when!}</Text>
      </div>
      {rule}
      {pull && (
        <div testId="thread-info-pull" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
          <Icon name="reviews" color={tone} size={14} />
          <Text size="xs" tone="muted">{`Pull request ${pullWords(pull)}`}</Text>
        </div>
      )}
      <Text size="xs" tone="subtle">{folder!}</Text>
    </div>
  )
}

/** The mark of a thread that is running, from the store that follows it; a plain spinner's place until there is one. */
function Marked({ shell, id }: { shell: Shell; id: string }) {
  const store = shell.session.thread(id)
  return store ? <ThreadMark store={store} /> : null
}

function Thread({ thread, shell, pickFolder, pull }: { thread: ThreadRow; shell: Shell; pickFolder: PickFolder; pull: Pull | null }) {
  const { colors } = useLook()
  const selected = shell.page.name === 'thread' && shell.page.id === thread.id
  const [over, setOver] = useState(false)
  const tip = useTip()
  // Read from disk only once the pointer has rested on the row.
  const info = useMemo(() => (tip.side ? threadInfo(thread.id) : null), [tip.side, thread.id])
  return (
    <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexShrink: 0, height: THREAD }}>
    <Finished running={thread.running} color={colors.success} />
    <Menu grow entries={threadMoves(thread, shell, pickFolder)} trigger={press => (
      <Row
        onMenu={press}
        // What the pointer finds by resting, the keyboard finds by arriving.
        onFocus={tip.on.onMouseEnter}
        onBlur={tip.on.onMouseLeave}
        testId={`thread-${thread.id}`}
        label={thread.title}
        selected={selected}
        marked
        onPress={() => shell.openThread(thread.id, thread.open)}
        end={
          thread.running ? (
            <Marked shell={shell} id={thread.id} />
          ) : thread.open ? (
            // Seen on the row under the pointer and on the open one.
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center' }}>
              {pull && <PullMark pr={pull} />}
              <div style={{ display: 'flex', visibility: over || selected ? 'visible' : 'hidden' }}>
                <IconButton testId={`close-${thread.id}`} icon="close" label="Close this chat" onPress={() => shell.closeThread(thread.id)} />
              </div>
            </div>
          ) : pull ? <PullMark pr={pull} /> : undefined
        }
      >
        <div {...tip.on} style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 1, flexGrow: 1, flexBasis: 0, minWidth: 0, height: THREAD }}>
          <Text tone={selected ? 'ink' : 'muted'} oneLine>{thread.title}</Text>
          <ThreadLine thread={thread} store={thread.running ? shell.session.thread(thread.id) : null} />
          {tip.side && info && <Tip side={tip.side} card={<Card info={info} pull={pull} testId={`thread-info-${thread.id}`} />} />}
        </div>
      </Row>
    )} />
    </div>
  )
}

export function Threads({ sidebar, shell, pickFolder }: { sidebar: Sidebar; shell: Shell; pickFolder: PickFolder }) {
  const { colors } = useLook()
  const all = [...sidebar.open, ...sidebar.saved]
  const rows = useLeaving(all)
  const drawn = useDrawn()
  const picked = shell.page.name === 'thread' ? shell.page.id : null
  // The branch's pull request belongs to the thread being worked in: the open one.
  const pull = usePull(sidebar.workspace)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1, ...fill, overflow: 'scroll', scrollbarColor: colors.hairlineStrong }}>
      {!!sidebar.phone?.length && (
        <div testId="from-phone" style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0 }}>
          <div style={{ paddingLeft: 8, paddingTop: 16, paddingBottom: 4, flexShrink: 0 }}>
            <Text size="xs" tone="subtle" weight={500}>From your phone</Text>
          </div>
          {sidebar.phone.map(thread => <Thread key={thread.id} thread={thread} shell={shell} pickFolder={pickFolder} pull={null} />)}
        </div>
      )}
      <div style={{ paddingLeft: 8, paddingTop: 16, paddingBottom: 4, flexShrink: 0 }}>
        <Text size="xs" tone="subtle" weight={500}>Threads</Text>
      </div>
      <Sliding row={THREAD} at={rows.findIndex(thread => thread.id === picked)}>
        {rows.map((thread, at) => (
          <Arrive key={thread.id} fresh={drawn.current} leaving={!!thread.leaving} at={at} row={THREAD}>
            <Thread thread={thread} shell={shell} pickFolder={pickFolder} pull={thread.id === picked ? pull : null} />
          </Arrive>
        ))}
      </Sliding>
      {sidebar.moreOpen && <Note>{sidebar.moreOpen}</Note>}
      {all.length === 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0 }}>
          <Note>No threads in this project yet.</Note>
          <Row testId="threads-new" label="Start a thread" onPress={shell.newThread}>
            <Icon name="newChat" color={colors.inkSubtle} />
            <Text tone="muted">Start a thread</Text>
          </Row>
        </div>
      )}
    </div>
  )
}
