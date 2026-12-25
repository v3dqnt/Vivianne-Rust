// Which language a piece of code is in: what its fence or file name says, else a guess from how it reads. The guess is
// for the code a model sends with no name on it, so it errs towards "no language" (drawn plain) over a wrong one.

const ALIASES: Record<string, string> = {
  sh: 'bash', shell: 'bash', zsh: 'bash', console: 'bash', terminal: 'bash',
  ps: 'powershell', ps1: 'powershell', pwsh: 'powershell',
  js: 'javascript', jsx: 'javascript', mjs: 'javascript', cjs: 'javascript', node: 'javascript',
  ts: 'typescript', mts: 'typescript', cts: 'typescript',
  py: 'python', python3: 'python', rs: 'rust', rb: 'ruby', kt: 'kotlin', cs: 'csharp', 'c#': 'csharp', 'c++': 'cpp', cc: 'cpp', hpp: 'cpp',
  yml: 'yaml', md: 'markdown', htm: 'html', golang: 'go', jsonc: 'json', json5: 'json', ini: 'toml',
}

/** The name a person would call each language by, for the label over a block. */
const LABELS: Record<string, string> = {
  bash: 'Shell', powershell: 'PowerShell', javascript: 'JavaScript', typescript: 'TypeScript', tsx: 'TSX', python: 'Python',
  rust: 'Rust', ruby: 'Ruby', kotlin: 'Kotlin', csharp: 'C#', cpp: 'C++', c: 'C', go: 'Go', java: 'Java', php: 'PHP', swift: 'Swift',
  json: 'JSON', yaml: 'YAML', toml: 'TOML', html: 'HTML', css: 'CSS', sql: 'SQL', markdown: 'Markdown', diff: 'Diff', lua: 'Lua',
  xml: 'XML', text: 'Text',
}

const EXTENSIONS: Record<string, string> = {
  rs: 'rust', ts: 'typescript', tsx: 'tsx', js: 'javascript', jsx: 'javascript', mjs: 'javascript', cjs: 'javascript', py: 'python',
  go: 'go', java: 'java', kt: 'kotlin', cs: 'csharp', c: 'c', h: 'c', cc: 'cpp', cpp: 'cpp', hpp: 'cpp', rb: 'ruby', php: 'php',
  swift: 'swift', lua: 'lua', json: 'json', toml: 'toml', yaml: 'yaml', yml: 'yaml', md: 'markdown', sh: 'bash', bash: 'bash',
  jsonl: 'json', ndjson: 'json', zsh: 'bash', ps1: 'powershell', css: 'css', html: 'html', htm: 'html', xml: 'xml', sql: 'sql', diff: 'diff', patch: 'diff',
}

/** What a fence called its language ("```ts title=a.ts", "{.rust}") as a name the highlighter knows. */
export function named(hint: string | undefined): string | undefined {
  const word = (hint ?? '').trim().toLowerCase().replace(/^[{.]+|[}]+$/g, '').split(/[\s,{=]/)[0] ?? ''
  if (!word || word === 'text' || word === 'txt' || word === 'plain' || word === 'plaintext' || word === 'output') return undefined
  return ALIASES[word] ?? word
}

/** The language a file name says. */
export function ofPath(path: string | undefined): string | undefined {
  const extension = /\.([A-Za-z0-9+#]+)$/.exec(path ?? '')?.[1]?.toLowerCase()
  return extension ? EXTENSIONS[extension] : undefined
}

/** A guess from the code itself; `undefined` when nothing in it is clear enough to bet on. */
export function guess(code: string): string | undefined {
  const text = code.trim()
  if (!text) return undefined
  const head = text.slice(0, 2000)
  const shebang = /^#!.*\b(ba|z)?sh\b/.exec(head)
  if (shebang) return 'bash'
  if (/^#!.*python/.test(head)) return 'python'
  if (/^#!.*node/.test(head)) return 'javascript'
  if (/^(diff --git|--- a\/|@@ -\d+)/m.test(head)) return 'diff'
  if (/^[[{]/.test(text)) {
    try { JSON.parse(text); return 'json' } catch { /* not JSON: it may be code that starts with a brace */ }
  }
  if (/^\s*<\?xml|^\s*<!doctype html|^\s*<html[\s>]/i.test(head)) return /html/i.test(head.slice(0, 40)) ? 'html' : 'xml'
  if (/^\s*(\$|>|PS [A-Z]:\\[^>]*>)\s+\S/m.test(head) && !/[;{}]\s*$/m.test(head)) return /^\s*PS [A-Z]:\\|(^|\n)\s*(Get|Set|New|Remove|Write)-[A-Z]\w+/.test(head) ? 'powershell' : 'bash'
  if (/(^|\n)\s*(Get|Set|New|Remove|Write|Invoke|Select|Where|ForEach)-[A-Z]\w+/.test(head) || /\$env:\w+/.test(head)) return 'powershell'
  if (/(^|\n)\s*(pub\s+)?(fn|struct|enum|impl|trait|mod|use)\s+\w/.test(head) || /\blet\s+mut\b/.test(head) || /::\w+\(/.test(head) && /\bfn\b/.test(head)) return 'rust'
  if (/(^|\n)\s*(def|class)\s+\w+.*:\s*$/m.test(head) || /(^|\n)\s*(from\s+\w[\w.]*\s+import|import\s+\w+)\s*$/m.test(head) || /\bprint\(/.test(head) && !/[;{]\s*$/m.test(head)) return 'python'
  if (/(^|\n)\s*(package\s+\w+|func\s+\w+\(|import\s+\()/.test(head) && /\bfunc\b|:=/.test(head)) return 'go'
  if (/\b(interface|type)\s+\w+\s*(<[^>]*>)?\s*(=|\{)|:\s*(string|number|boolean)\b|\bas\s+const\b/.test(head)) return 'typescript'
  if (/(^|\n)\s*(const|let|var|function|export|import)\s+[\w{*]/.test(head) || /=>\s*[{(]|\bconsole\.log\(/.test(head)) return 'javascript'
  if (/(^|\n)\s*(select|insert\s+into|update|delete\s+from|create\s+table|alter\s+table)\b/i.test(head)) return 'sql'
  if (/^\s*[\w.-]+\s*\{[^}]*:\s*[^}]*;/m.test(head) || /(^|\n)\s*[.#]?[\w-]+\s*\{\s*$/m.test(head) && /:\s*[^;]+;/.test(head)) return 'css'
  if (/^\s*\[[\w.-]+\]\s*$/m.test(head) && /^\s*[\w.-]+\s*=\s*\S/m.test(head)) return 'toml'
  if (/^\s*[\w.-]+:\s*(\S.*)?$/m.test(head) && /(^|\n)\s*-\s+\S/.test(head) && !/[;{}]/.test(head)) return 'yaml'
  if (/^\s*<([A-Za-z][\w-]*)(\s[^>]*)?>[\s\S]*<\/\1>/.test(head)) return 'html'
  return undefined
}

/** The language to draw with, and the label for it. A name given outranks a file's, which outranks a guess. */
export function languageOf(code: string, hint?: string, path?: string): { id: string | undefined; label: string } {
  const id = named(hint) ?? ofPath(path) ?? guess(code)
  return { id, label: id ? LABELS[id] ?? id : hint?.trim() || 'Text' }
}
