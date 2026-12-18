// One entry of the transcript.
import type { Item } from '../../bridge'
import { Said } from './Said'
import { Thought } from './Thought'
import type { ThreadState, ThreadStore } from './store'
import { Approval, Notice } from './Notices'
import { Asking } from './Asking'
import { CallCard } from './CallCard'
import { PlanCard } from './PlanCard'
import { Tool } from './Tool'

export function Entry({ item, index, revealed, cards, plan, flipped, live, store }: {
  item: Item
  index: number
  revealed: boolean
  cards: ThreadState['cards']
  plan: boolean
  flipped: string[]
  /** The newest entry of a run that is working. */
  live: boolean
  store: ThreadStore
}) {
  switch (item.kind) {
    case 'user':
    case 'assistant':
      return <Said text={item.value} mine={item.kind === 'user'} index={index} revealed={revealed} cards={cards} plan={plan} store={store} />
    case 'thought':
      return <Thought text={item.value} index={index} live={live} open={flipped.includes(`thought-${index}`)} store={store} />
    case 'notice':
      return <Notice kind="info" words={item.value} index={index} />
    case 'alert':
      return <Notice kind={item.value[0]} words={item.value[1]} index={index} />
    case 'tool':
      if (item.value.name === 'present_plan') return <PlanCard tool={item.value} waiting={plan} store={store} />
      return <Tool tool={item.value} flipped={flipped.includes(`tool-${item.value.id}`)} store={store} />
    case 'call':
      return <CallCard call={item.value} />
    case 'approval':
      return <Approval {...item.value} store={store} />
    case 'question':
      return <Asking {...item.value} store={store} />
  }
}
