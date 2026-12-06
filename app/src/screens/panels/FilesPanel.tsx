// The folder's files as a tree, and the one picked: its contents or what changed in it.
import { useState } from 'react'
import type { files } from '../../bridge'
import { Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Scroll } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { OpenedView } from './OpenedView'

export function FilesPanel({ root, calls }: { root: string; calls: typeof files }) {
  const { colors } = useLook()
  const [expanded, setExpanded] = useState<string[]>([])
  const [picked, setPicked] = useState<string | null>(null)
  const tree = useResource(() => calls.tree(root, expanded), expanded.join('\n'), 3000)
  // Expanding reads again; the last tree stays on screen meanwhile.
  const [shown, setShown] = useState(tree.data)
  if (tree.data && tree.data !== shown) setShown(tree.data)
  const rows = tree.data ?? shown
  const toggle = (path: string) => setExpanded(now => (now.includes(path) ? now.filter(one => one !== path) : [...now, path]))
  if (picked) return <OpenedView key={picked} path={picked} calls={calls} onBack={() => setPicked(null)} />
  return (
    <Scroll padding={8}>
      {tree.problem && <Text tone="danger">{tree.problem}</Text>}
      {!rows && !tree.problem && <Text tone="subtle">Reading…</Text>}
      <div style={{ display: 'flex', flexDirection: 'column' }}>
        {rows?.map(row => (
          <Row key={row.path} testId={`file-${row.name}`} label={row.name} onPress={() => (row.dir ? toggle(row.path) : setPicked(row.path))}>
            <div style={{ display: 'flex', width: row.depth * 12, flexShrink: 0 }} />
            {row.dir ? <Icon name={row.expanded ? 'chevronDown' : 'chevronRight'} color={colors.inkSubtle} size={13} /> : <Icon name="page" color={colors.inkSubtle} size={13} />}
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text oneLine>{row.name}</Text>
            </div>
            {row.mark && <text style={{ fontSize: 11, color: colors.accentText }}>{row.mark}</text>}
          </Row>
        ))}
      </div>
    </Scroll>
  )
}
