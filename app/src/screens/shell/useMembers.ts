// The shared projects you belong to, for the project's menu. Nothing is asked of the service unless you have signed in
// before.
import { useEffect, useState } from 'react'
import type { ExploreCalls } from '../explore/Explore'
import type { Member } from './Banner'

export function useMembers(shared: ExploreCalls | undefined, page: string): Member[] {
  const [members, setMembers] = useState<Member[]>([])
  useEffect(() => {
    // A service that cannot be reached leaves the menu without them; their page says why.
    shared?.run({ call: 'connectIfSignedIn' }).then(next => setMembers(next.front.yours), () => {})
  }, [shared])
  // Joining or leaving happens on their page, so the list is looked at again on leaving it.
  useEffect(() => {
    if (shared) setMembers(shared.page().front.yours)
  }, [shared, page])
  return members
}
