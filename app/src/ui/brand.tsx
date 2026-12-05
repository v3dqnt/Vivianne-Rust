// A company's mark beside a name: its logo when the app has one, otherwise the name's first letter on a tile whose
// colour is chosen from the name, so the same name always looks the same.
import claude from './icons/brand-claude.svg' with { type: 'text' }
import copilot from './icons/brand-githubcopilot.svg' with { type: 'text' }
import gemini from './icons/brand-googlegemini.svg' with { type: 'text' }
import openai from './icons/brand-openai.svg' with { type: 'text' }
import { useLook } from './theme'

const MARKS: Record<string, string> = {
  anthropic: claude, claude, 'claude-acp': claude, 'claude-code': claude,
  openai, codex: openai, 'codex-acp': openai,
  gemini, 'gemini-cli': gemini,
  'github-copilot': copilot, copilot, 'copilot-acp': copilot,
}

const TONES = ['#3b5b8a', '#5b4b8a', '#8a4b6b', '#8a5b3b', '#4b7a5b', '#3b7a82', '#7a6b3b', '#6b4b3b']

const tone = (name: string) => TONES[[...name].reduce((sum, letter) => (Math.imul(sum, 31) + letter.charCodeAt(0)) >>> 0, 0) % TONES.length]!

export function BrandTile({ id, name, size = 22 }: { id: string; name: string; size?: number }) {
  const { colors, scale } = useLook()
  const mark = MARKS[id.toLowerCase()]
  const side = size * scale
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: side, height: side, borderRadius: side * 0.26, backgroundColor: mark ? colors.surface2 : tone(name) }}>
      {mark ? (
        <svg source={mark.replaceAll('currentColor', '#000')} style={{ width: side * 0.64, height: side * 0.64, color: colors.ink }} />
      ) : (
        <text style={{ color: '#ffffff', fontSize: side * 0.5, fontWeight: 600 }}>{(name[0] ?? '?').toUpperCase()}</text>
      )}
    </div>
  )
}
