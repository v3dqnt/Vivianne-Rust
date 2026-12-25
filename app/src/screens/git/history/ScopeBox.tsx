// Choosing which branch's commits are listed. A repository can have hundreds of branches, so they are searched.
import { useState } from 'react'
import type { GitListed, GitScope } from '../../../bridge'
import { Row } from '../../../ui/button'
import { Box } from '../../../ui/dialog'
import { Icon } from '../../../ui/icon'
import { SearchBar } from '../../../ui/search'
import { Clipped, Text } from '../../../ui/text'
import { useLook } from '../../../ui/theme'

const KIND = { head: '', branch: '', remote: 'remote', tag: 'tag' } as const

export const scopeWords = (scope: GitScope) => (scope.of === 'all' ? 'All branches' : scope.of === 'current' ? 'Checked out' : scope.name.replace(/^refs\/(heads|remotes|tags)\//, ''))

export function ScopeBox({ listed, scope, onPick, onClose }: { listed: GitListed[]; scope: GitScope; onPick: (scope: GitScope) => void; onClose: () => void }) {
  const { colors } = useLook()
  const [typed, setTyped] = useState('')
  const found = listed.filter(one => one.name.toLowerCase().includes(typed.trim().toLowerCase()))
  const pick = (next: GitScope) => {
    onPick(next)
    onClose()
  }
  const row = (testId: string, next: GitScope, note = '') => {
    const on = scope.of === next.of && (scope.of !== 'ref' || (next.of === 'ref' && scope.name === next.name))
    return (
      <Row key={testId} testId={testId} label={scopeWords(next)} selected={on} onPress={() => pick(next)}>
        <div style={{ display: 'flex', width: 14, flexShrink: 0 }}>{on && <Icon name="check" size={13} color={colors.accentText} />}</div>
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}><Clipped>{scopeWords(next)}</Clipped></div>
        {note && <Text size="xs" tone="subtle">{note}</Text>}
      </Row>
    )
  }
  return (
    <Box testId="scope-box" width={440} title="Show commits of" onClose={onClose}>
      <div style={{ display: 'flex', flexDirection: 'row' }}>
        <SearchBar testId="scope-search" label="Find a branch or tag" placeholder="Find a branch or tag" autoFocus onChange={setTyped} onEnter={() => found[0] && pick({ of: 'ref', name: found[0].full })} />
      </div>
      <virtual-list estimatedItemHeight={30} style={{ display: 'flex', width: '100%', height: 320, scrollbarColor: colors.hairlineStrong }}>
        {!typed && row('scope-all', { of: 'all' })}
        {!typed && row('scope-current', { of: 'current' })}
        {found.map(one => row(`scope-${one.full}`, { of: 'ref', name: one.full }, KIND[one.kind]))}
        {found.length === 0 && typed && <Text tone="subtle">No branch or tag has that name.</Text>}
      </virtual-list>
    </Box>
  )
}
