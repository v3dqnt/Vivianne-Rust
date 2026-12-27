// A thread: its transcript, following what is new, over the message box.
import { span } from '../../ui/grid'
import { useSyncExternalStore, type ReactNode } from 'react'
import { useFit } from '../../ui/code'
import { useLook } from '../../ui/theme'
import { Question } from './boxes'
import { UndoBox } from './UndoBox'
import { Composer } from './Composer'
import { Greeting, Starts } from './Empty'
import { blocks } from './clusters'
import { Cluster } from './Cluster'
import { Entry } from './Entry'
import { ProjectMenu, type Place } from './ProjectMenu'
import { Standing } from './Standing'
import type { ThreadState, ThreadStore } from './store'
import { Working } from './Working'
import { Nudges } from './Nudges'
import { fill } from '../../ui/layout'

/** The widest a line of conversation is, by the person's choice; bigger text keeps about as many characters on it. */
// The reading column, in spans of the layout grid (616, 723 and 960 wide).
const COLUMN = { narrow: span(6), normal: span(7), wide: span(9) } as const

/** A conversation with someone other than a project's agent: what they are called, how an empty one opens, and what sits
 * under the box in place of the project. */
export interface Someone {
  name: string
  title: string
  hint: string
  starts: readonly string[]
  under: ReactNode
}

export function Chat({ store, onNewThread, folder, project, place, onSettings, someone }: {
  someone?: Someone
  onSettings?: () => void
  place?: Place
  store: ThreadStore
  onNewThread?: () => void
  folder?: string
  /** The folder's name, for a thread nothing has been said in yet. */
  project?: string
}) {
  const { colors, scale, width, density } = useLook()
  // A narrow window gives its margins back to the words.
  const { narrow } = useFit()
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  const column = { display: 'flex', flexDirection: 'column', gap: 4, width: '100%', maxWidth: COLUMN[width] * scale } as const
  const boxes = (
    <>
      {(state.asking === 'undo' || state.asking === 'rewind') && <UndoBox kind={state.asking} store={store} />}
      {state.asking && state.asking !== 'undo' && state.asking !== 'rewind' && <Question asking={state.asking} store={store} />}
    </>
  )
  const empty = state.items.length === 0
  // A plan awaiting approval is the last reply while planning, once the agent has stopped.
  // A plan sent through present_plan is that card, if it came after the person's last message.
  const plan = !empty && !state.running && store.planReady() ? planAt(state.items) : -1
  // One tree for an empty thread and a begun one: the message box must stay the same box, or the caret leaves it when
  // the first words move it to the bottom. What is not shown leaves its place empty.
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: empty ? 'center' : 'flex-start', ...fill, position: 'relative', paddingLeft: narrow ? 16 : 32, paddingRight: narrow ? 16 : 32, paddingBottom: empty ? 72 : 10, gap: 8 }}>
      {!empty && (
        <virtual-list alignment="bottom" followTail estimatedItemHeight={80} style={{ width: '100%', ...fill, scrollbarColor: colors.hairlineStrong }}>
          {blocks(state.items).map((block, at, all) => {
            const first = block.kind === 'one' ? block.index : block.indices[0]!
            const newest = at === all.length - 1
            return (
              // An entry never moves: the transcript only grows or is replaced.
              <div key={first} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', width: '100%', paddingTop: density === 'compact' ? 8 : 16, paddingBottom: newest ? 20 : 0 }}>
                <div testId={`entry-${first}`} style={column}>
                  {block.kind === 'cluster' ? (
                    <Cluster indices={block.indices} items={block.indices.map(n => state.items[n]!)} newest={newest} live={state.running && newest} flipped={state.flipped} store={store} />
                  ) : (
                    <Entry item={state.items[block.index]!} index={block.index} revealed={state.revealed.includes(block.index)} cards={state.cards} plan={block.index === plan} flipped={state.flipped} live={state.running && block.index === state.items.length - 1} store={store} />
                  )}
                </div>
              </div>
            )
          }).concat(
            state.since !== null ? [
              // What the run is doing, as the newest line of the conversation.
              <div key="working" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', width: '100%', paddingBottom: 20 }}>
                <div style={column}>
                  <Working state={state} since={state.since} />
                </div>
              </div>,
            ] : [],
          )}
        </virtual-list>
      )}
      <div testId="composer-column" style={empty ? { ...column, gap: 18 } : column}>
        {empty && <Greeting project={project ?? 'this project'} title={someone?.title} hint={someone?.hint} />}
        <Standing state={state} store={store} folder={folder} />
        <Composer state={state} store={store} onNewThread={onNewThread} onSettings={onSettings} place={place} name={someone?.name} under={empty ? fill => <Starts fill={fill} starts={someone?.starts} /> : undefined} />
        {someone?.under}
        {place && (
          // Where the work happens, under the box rather than in it: the project and its branch or worktree.
          <div testId="composer-place" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', minWidth: 0, paddingLeft: 6 }}>
            <ProjectMenu place={place} branch={state.figures?.branch ?? null} />
          </div>
        )}
      </div>
      {boxes}
      <Nudges nudges={state.nudges} store={store} />
    </div>
  )
}

/** Where the plan waiting for approval is: the last plan card of this turn, else the last reply. */
function planAt(items: ThreadState['items']): number {
  const kinds = items.map(item => item.kind)
  let card = -1
  items.forEach((item, at) => { if (item.kind === 'tool' && item.value.name === 'present_plan') card = at })
  return card > kinds.lastIndexOf('user') ? card : kinds.lastIndexOf('assistant')
}
