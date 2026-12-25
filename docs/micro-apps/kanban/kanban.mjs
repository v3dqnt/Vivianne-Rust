// A kanban board as a Vivianne micro-app. Node 22, no dependencies.
import { createServer } from 'node:http'
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, join } from 'node:path'
import { connect } from '../sdk.mjs'

const COLUMNS = ['Todo', 'Doing', 'Done']
const home = process.env.VIV_HOME ?? join(homedir(), '.viv')
/** What a new board holds, and where an older single board was kept before boards were per project. */
const STARTER = { next: 4, cards: [
  { id: 1, title: 'Write the micro-app guide', column: 'Done' },
  { id: 2, title: 'Route approvals to the person', column: 'Doing' },
  { id: 3, title: 'Show panels in the desktop app', column: 'Todo' },
] }
const legacy = join(home, 'apps', 'kanban.json')

const app = await connect({ id: 'kanban', name: 'Kanban', version: '0.1.0', capabilities: ['tools', 'panels'], icon: 'dashboard' })

// One board for each project, in the app's own folder under Vivianne's home (`apps/kanban/projects/<project>/`), never
// in the project itself. A tool names its project, or gets the first one the person approved.
let board, file, project
const use = async wanted => {
  const next = wanted ?? app.projects[0]
  if (!next) throw new Error('no project was approved for this app')
  if (next === project) return
  file = join(await app.storeDir(next), 'board.json')
  board = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : existsSync(legacy) ? JSON.parse(readFileSync(legacy, 'utf8')) : structuredClone(STARTER)
  project = next
}
await use()

const WIDTH = 30
const cut = t => (t.length > WIDTH - 2 ? t.slice(0, WIDTH - 3) + '…' : t)
/** The board as text, the columns side by side. */
const text = () => {
  const cols = COLUMNS.map(c => {
    const ks = board.cards.filter(k => k.column === c)
    return [`${c} (${ks.length})`, '─'.repeat(WIDTH - 2), ...ks.map(k => cut(`#${k.id} ${k.title}`))]
  })
  const rows = Math.max(...cols.map(c => c.length))
  return Array.from({ length: rows }, (_, i) => cols.map(c => (c[i] ?? '').padEnd(WIDTH)).join('').trimEnd()).join('\n')
}
const clean = s => String(s ?? '').replace(/[\u0000-\u001f]/g, ' ').trim().slice(0, 120)
/** The board as columns of cards; each card has a button for every other column. */
const columns = () =>
  COLUMNS.map(c => ({
    title: c,
    cards: board.cards.filter(k => k.column === c).map(k => ({ id: String(k.id), title: k.title, actions: COLUMNS.filter(x => x !== c) })),
  }))
const save = async () => {
  writeFileSync(file, JSON.stringify(board))
  await app.call('panel.set', { title: `Kanban · ${basename(project)}`, text: text(), columns: columns() })
}
const add = (title, column = 'Todo') => {
  if (!COLUMNS.includes(column)) throw new Error(`column is one of ${COLUMNS.join(', ')}`)
  const t = clean(title)
  if (!t) throw new Error('title needed')
  const card = { id: board.next++, title: t, column }
  board.cards.push(card)
  return card
}
const move = (id, column) => {
  if (!COLUMNS.includes(column)) throw new Error(`column is one of ${COLUMNS.join(', ')}`)
  const card = board.cards.find(k => k.id === Number(id))
  if (!card) throw new Error(`no card #${id}`)
  card.column = column
  return card
}

await app.tool(
  { name: 'kanban_list', description: 'Show the kanban board.', input_schema: { type: 'object', properties: { project: { type: 'string' } } } },
  async a => (await use(a.project), { text: text() }),
)
await app.tool(
  {
    name: 'kanban_add',
    description: 'Add a card to the kanban board (column Todo, Doing or Done; default Todo).',
    input_schema: { type: 'object', properties: { title: { type: 'string' }, column: { type: 'string' }, project: { type: 'string' } }, required: ['title'] },
  },
  async a => {
    await use(a.project)
    const c = add(a.title, a.column)
    await save()
    return { text: `added #${c.id} to ${c.column}` }
  },
)
await app.tool(
  {
    name: 'kanban_move',
    description: 'Move a kanban card to another column (Todo, Doing or Done).',
    input_schema: { type: 'object', properties: { id: { type: 'integer' }, column: { type: 'string' }, project: { type: 'string' } }, required: ['id', 'column'] },
  },
  async a => {
    await use(a.project)
    const c = move(a.id, a.column)
    await save()
    return { text: `#${c.id} is now in ${c.column}` }
  },
)
await save()

// A button the person pressed on a card in the app's window: move that card.
setInterval(async () => {
  try {
    const { presses } = await app.call('panel.actions', {})
    for (const p of presses) {
      try {
        move(p.card, p.action)
      } catch {}
    }
    if (presses.length) await save()
  } catch {}
}, 700)

const page = () => `<!doctype html><meta charset=utf-8><title>Kanban</title>
<style>
:root{color-scheme:dark}*{box-sizing:border-box}
body{margin:0;font:14px/1.45 system-ui,sans-serif;background:#0f1115;color:#e6e8ec;padding:28px}
h1{font-size:15px;font-weight:600;margin:0 0 4px;letter-spacing:.02em}p.sub{margin:0 0 22px;color:#8b93a1;font-size:12.5px}
.board{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:16px;align-items:start}
.col{background:#161920;border:1px solid #232733;border-radius:12px;padding:12px;min-height:220px}
.col h2{font-size:12px;text-transform:uppercase;letter-spacing:.08em;color:#9aa3b2;margin:2px 4px 10px;display:flex;justify-content:space-between}
.col h2 b{color:#6b7380;font-weight:500}
.card{background:#1d212b;border:1px solid #2a3040;border-radius:9px;padding:10px 11px;margin-bottom:8px;display:flex;gap:8px;align-items:flex-start;justify-content:space-between}
.card span.id{color:#6b7380;font-size:11.5px;margin-right:6px}
.moves{display:flex;gap:4px;flex:none}
button{background:#262c3a;color:#c9cfdb;border:1px solid #333b4d;border-radius:6px;font:inherit;font-size:11.5px;padding:2px 7px;cursor:pointer}
button:hover{background:#303849;color:#fff}
.Todo h2{color:#8ab4ff}.Doing h2{color:#f2c46d}.Done h2{color:#7fd6a0}
form{margin-top:18px;display:flex;gap:8px}input{flex:1;max-width:360px;background:#161920;border:1px solid #2a3040;border-radius:8px;color:inherit;padding:8px 10px;font:inherit}
</style>
<h1>Kanban</h1><p class=sub>A Vivianne micro-app. The agent can add and move cards with its tools.</p>
<div class=board id=b></div>
<form id=f><input id=t placeholder="New card" maxlength=120><button>Add</button></form>
<script>
const C=${JSON.stringify(COLUMNS)};
const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
async function draw(){const d=await (await fetch('/board.json')).json();
b.innerHTML=C.map(c=>{const ks=d.cards.filter(k=>k.column===c);
return '<div class="col '+c+'"><h2>'+c+'<b>'+ks.length+'</b></h2>'+ks.map(k=>'<div class=card><div><span class=id>#'+k.id+'</span>'+esc(k.title)+'</div><div class=moves>'+C.filter(x=>x!==c).map(x=>'<button onclick="mv('+k.id+',\\''+x+'\\')" title="Move to '+x+'">'+x[0]+'</button>').join('')+'</div></div>').join('')+'</div>'}).join('')}
async function mv(id,column){await fetch('/move',{method:'POST',body:JSON.stringify({id,column})});draw()}
f.onsubmit=async e=>{e.preventDefault();if(!t.value.trim())return;await fetch('/add',{method:'POST',body:JSON.stringify({title:t.value})});t.value='';draw()}
draw();setInterval(draw,2000)
</script>`

const server = createServer(async (req, res) => {
  const host = req.headers.host ?? ''
  if (!/^(127\.0\.0\.1|localhost):\d+$/.test(host)) return res.writeHead(403).end()
  if (req.method === 'GET' && req.url === '/') return res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(page())
  if (req.method === 'GET' && req.url === '/board.json') return res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify(board))
  if (req.method === 'POST' && (req.url === '/move' || req.url === '/add')) {
    let body = ''
    for await (const chunk of req) if ((body += chunk).length > 4096) return res.writeHead(413).end()
    try {
      const a = JSON.parse(body)
      req.url === '/add' ? add(a.title, a.column) : move(a.id, a.column)
      await save()
      return res.writeHead(204).end()
    } catch (e) {
      return res.writeHead(400).end(String(e.message))
    }
  }
  res.writeHead(404).end()
})
server.listen(Number(process.env.KANBAN_PORT ?? 0), '127.0.0.1', () =>
  console.log(`Kanban board: http://127.0.0.1:${server.address().port}/`),
)
