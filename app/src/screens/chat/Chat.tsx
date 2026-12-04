// A thread: its transcript, following what is new, over the message box.
import { useSyncExternalStore } from 'react'
import { useLook } from '../../ui/theme'
import { ModelBox, Question } from './boxes'
import { Composer } from './Composer'
import { Greeting, Starts } from './Empty'
import { Entry } from './Entry'
import { Standing } from './Standing'
import type { ThreadStore } from './store'
import { Working } from './Working'

/** The widest a line of conversation is, by the person's choice. */
const COLUMN = { narrow: 640, normal: 720, wide: 880 } as const

export function Chat({ store, onNewThread, folder, project }: {
  store: ThreadStore
  onNewThread?: () => void
  folder?: string
  /** The folder's name, for a thread nothing has been said in yet. */
  project?: string
}) {
  const { colors, width, density } = useLook()
  const state = useSyncExternalStore(store.subscribe, store.snapshot)
  const column = { display: 'flex', flexDirection: 'column', gap: 6, width: '100%', maxWidth: COLUMN[width] } as const
  const boxes = (
    <>
      {state.picker && <ModelBox state={state} store={store} />}
      {state.asking && <Question asking={state.asking} store={store} />}
    </>
  )
  if (state.items.length === 0) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', flexGrow: 1, minHeight: 0, paddingLeft: 32, paddingRight: 32, paddingBottom: 72 }}>
        <div testId="composer-column" style={{ ...column, gap: 18 }}>
          <Greeting project={project ?? 'this project'} />
          <Standing state={state} store={store} folder={folder} />
          <Composer state={state} store={store} onNewThread={onNewThread} under={fill => <Starts fill={fill} />} />
        </div>
        {boxes}
      </div>
    )
  }
  // A plan awaiting approval is the last reply while planning, once the agent has stopped.
  const plan = !state.running && store.planReady() ? state.items.map(item => item.kind).lastIndexOf('assistant') : -1
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexGrow: 1, minHeight: 0, paddingLeft: 32, paddingRight: 32, paddingBottom: 16, gap: 8 }}>
      <virtual-list alignment="bottom" followTail estimatedItemHeight={80} style={{ width: '100%', flexGrow: 1, minHeight: 0, scrollbarColor: colors.hairlineStrong }}>
        {state.items.map((item, index) => (
          // An entry never moves: the transcript only grows or is replaced.
          <div key={index} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', width: '100%', paddingTop: density === 'compact' ? 10 : 16 }}>
            <div testId={`entry-${index}`} style={column}>
              <Entry item={item} index={index} revealed={state.revealed.includes(index)} cards={state.cards} plan={index === plan} flipped={state.flipped} live={state.running && index === state.items.length - 1} store={store} />
            </div>
          </div>
        ))}
      </virtual-list>
      <div testId="composer-column" style={column}>
        <Standing state={state} store={store} folder={folder} />
        {state.since !== null && <Working state={state} since={state.since} />}
        <Composer state={state} store={store} onNewThread={onNewThread} />
      </div>
      {boxes}
    </div>
  )
}
