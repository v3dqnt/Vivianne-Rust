// A shell in the folder. Press in it to type; Rust keeps the screen and turns keys into what the shell reads. `open`
// says whether the shell ends when this goes away.
import { useEffect, useRef, useState } from 'react'
import type { terminal, TerminalRun } from '../../bridge'
import { PressButton } from '../../ui/button'
import { words } from '../../ui/resource'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { fill } from '../../ui/layout'

const COLUMNS = 60
const LINES = 32

type Shell = ReturnType<typeof terminal>

export function TerminalPanel({ folder, open, command, columns = COLUMNS, lines: rows = LINES }: { folder: string; open: typeof terminal; command?: string; columns?: number; lines?: number }) {
  const { colors } = useLook()
  const shell = useRef<Shell | null>(null)
  const [lines, setLines] = useState<TerminalRun[][]>([])
  const [ended, setEnded] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const [round, setRound] = useState(0)

  useEffect(() => {
    let live: Shell | null = null
    const draw = () => {
      if (!live) return
      setLines(live.lines())
      setEnded(live.ended())
    }
    try {
      setProblem(null)
      setEnded(false)
      live = open(folder, columns, rows, draw, command ?? null)
      shell.current = live
      draw()
    } catch (error) {
      setProblem(words(error))
    }
    return () => {
      shell.current = null
      const closing = live
      live = null
      closing?.close()
    }
  }, [folder, open, command, round])

  useEffect(() => shell.current?.resize(columns, rows), [columns, rows])

  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, gap: 6, padding: 8 }}>
      {problem && <Text testId="problem" tone="danger">{problem}</Text>}
      <div
        testId="terminal"
        role="document"
        aria-label={lines.map(line => line.map(run => run.text).join('')).join('\n')}
        tabIndex={0}
        autoFocus
        onKeyDown={event => {
          const modifiers = event.modifiers
          const taken = shell.current?.press({ key: event.key ?? '', text: event.keyChar ?? null, ctrl: !!modifiers?.ctrl, alt: !!modifiers?.alt, shift: !!modifiers?.shift })
          // Tab and the arrows belong to the shell while it takes them.
          if (taken) {
            event.preventDefault()
            event.stopPropagation()
          }
        }}
        onScroll={event => shell.current?.scroll(Math.sign(event.deltaY ?? 0) * 3)}
        style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0, overflow: 'hidden', padding: 8, borderRadius: radius.control, borderWidth: 1, borderColor: colors.hairline, backgroundColor: colors.recess, focusVisible: { borderColor: colors.accentText } }}
      >
        {lines.map((line, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, height: 16 }}>
            {line.map((run, index) => (
              <text
                key={index}
                style={{ color: run.fg ?? colors.ink, backgroundColor: run.bg ?? 'transparent', fontFamily: 'Consolas', fontSize: 12, lineHeight: 16, fontWeight: run.bold ? 700 : 400, textDecoration: run.underline ? 'underline' : 'none', whiteSpace: 'nowrap' }}
              >
                {run.text}
              </text>
            ))}
          </div>
        ))}
      </div>
      {ended && (
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <Text tone="subtle">The shell ended.</Text>
          <PressButton testId="terminal-again" onPress={() => setRound(n => n + 1)}>Start another</PressButton>
        </div>
      )}
    </div>
  )
}
