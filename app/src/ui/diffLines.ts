// A unified diff read into the lines a person sees: file names, hunks, and what was kept, added and taken out.

export interface DiffLine {
  kind: 'file' | 'hunk' | 'kept' | 'added' | 'removed' | 'note'
  text: string
  /** Its number in the new file, or in the old one for a line taken out. */
  number?: number
}

export function diffLines(patch: string): DiffLine[] {
  const lines: DiffLine[] = []
  let inHunk = false
  let before = 0
  let after = 0
  for (const raw of patch.replace(/\n$/, '').split('\n')) {
    const line = raw.replace(/\r$/, '')
    const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(line)
    if (hunk) {
      inHunk = true
      before = Number(hunk[1])
      after = Number(hunk[2])
      lines.push({ kind: 'hunk', text: line })
    } else if (line.startsWith('diff --git ')) {
      inHunk = false
      lines.push({ kind: 'file', text: line.slice(line.lastIndexOf(' b/') + 3) })
    } else if (!inHunk) {
      // The header's other lines say nothing the file's name has not.
      if (/^(Binary files|rename |new file|deleted file)/.test(line)) lines.push({ kind: 'note', text: line })
    } else if (line.startsWith('+')) lines.push({ kind: 'added', text: line.slice(1), number: after++ })
    else if (line.startsWith('-')) lines.push({ kind: 'removed', text: line.slice(1), number: before++ })
    else if (line.startsWith('\\')) lines.push({ kind: 'note', text: line.slice(2) })
    else {
      before++
      lines.push({ kind: 'kept', text: line.slice(1), number: after++ })
    }
  }
  return lines
}
