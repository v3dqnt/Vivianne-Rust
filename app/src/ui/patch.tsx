// A unified diff. GPUIX paints it where Windows cannot read it, so the element around it carries the text.
import { useLook } from './theme'
import { fill } from './layout'

export function Patch({ patch, scroll, testId }: { patch: string; scroll?: boolean; testId?: string }) {
  const { colors } = useLook()
  const size = scroll ? fill : { width: '100%' } as const
  return (
    <div testId={testId} role="document" aria-label={patch.slice(0, 20_000)} style={{ display: 'flex', flexDirection: 'column', ...size }}>
      <diff
        patch={patch}
        wordDiff
        scroll={scroll}
        theme={{ text: colors.ink, codeText: colors.ink, fontMono: 'Consolas' }}
        style={size}
      />
    </div>
  )
}
