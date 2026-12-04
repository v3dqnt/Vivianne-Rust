// A unified diff. GPUIX paints it where Windows cannot read it, so the element around it carries the text.
import { useLook } from './theme'

export function Patch({ patch, scroll, testId }: { patch: string; scroll?: boolean; testId?: string }) {
  const { colors } = useLook()
  const fill = scroll ? { flexGrow: 1, minHeight: 0, width: '100%' } as const : { width: '100%' } as const
  return (
    <div testId={testId} role="document" aria-label={patch.slice(0, 20_000)} style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <diff
        patch={patch}
        wordDiff
        scroll={scroll}
        theme={{ text: colors.ink, codeText: colors.ink, fontMono: 'Consolas' }}
        style={fill}
      />
    </div>
  )
}
