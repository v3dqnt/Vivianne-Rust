// A reply cut at its fenced code blocks, which are drawn apart so their lines wrap.

/** `lang` is what the fence named, if anything. */
export type Block = { kind: 'words' | 'code'; text: string; lang?: string }

export function blocks(source: string): Block[] {
  const out: Block[] = []
  let words: string[] = []
  let code: string[] | null = null
  let fence = ''
  let lang = ''
  const said = () => {
    if (words.join('').trim()) out.push({ kind: 'words', text: words.join('\n') })
    words = []
  }
  for (const line of source.split('\n')) {
    const mark = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line.replace(/\r$/, ''))
    if (code === null) {
      if (mark) {
        said()
        fence = mark[1]!
        lang = mark[2]!.trim().split(/\s/)[0] ?? ''
        code = []
      } else words.push(line)
    } else if (mark && mark[1]!.startsWith(fence) && !mark[2]!.trim()) {
      out.push({ kind: 'code', text: code.join('\n'), ...(lang ? { lang } : {}) })
      code = null
    } else code.push(line)
  }
  // A block still being written runs to the end.
  if (code !== null) out.push({ kind: 'code', text: code.join('\n'), ...(lang ? { lang } : {}) })
  said()
  return out
}
