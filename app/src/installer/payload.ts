// The files an installer carries, packed into one blob: a length, a JSON list of files, then each file deflated.
// Written by `installer/build.ts`, read here with progress. No dependencies: `node:zlib` is in the runtime.
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join, normalize, relative } from 'node:path'
import { deflateSync, inflateSync } from 'node:zlib'

/** Makes a folder unless it is there. Bun on Windows throws EEXIST for a read-only one that exists, such as the Start menu's. */
export function ensureDir(dir: string) {
  if (!existsSync(dir)) mkdirSync(dir, { recursive: true })
}

interface Entry {
  path: string
  size: number
  offset: number
  packed: number
}

/** Packs `files` (paths relative to the install folder, with their bytes). */
export function pack(files: { path: string; bytes: Uint8Array }[]): Uint8Array {
  const blobs = files.map(file => deflateSync(file.bytes, { level: 6 }))
  let offset = 0
  const entries: Entry[] = files.map((file, index) => {
    const entry = { path: file.path.replaceAll('\\', '/'), size: file.bytes.length, offset, packed: blobs[index].length }
    offset += blobs[index].length
    return entry
  })
  const head = new TextEncoder().encode(JSON.stringify(entries))
  const out = new Uint8Array(4 + head.length + offset)
  new DataView(out.buffer).setUint32(0, head.length, true)
  out.set(head, 4)
  let at = 4 + head.length
  for (const blob of blobs) {
    out.set(blob, at)
    at += blob.length
  }
  return out
}

function entries(blob: Uint8Array): { list: Entry[]; start: number } {
  const length = new DataView(blob.buffer, blob.byteOffset, blob.byteLength).getUint32(0, true)
  const list = JSON.parse(new TextDecoder().decode(blob.subarray(4, 4 + length))) as Entry[]
  return { list, start: 4 + length }
}

/** The files and their unpacked sizes, for showing the total. */
export function listing(blob: Uint8Array): { path: string; size: number }[] {
  return entries(blob).list.map(({ path, size }) => ({ path, size }))
}

/** Whether `path` stays inside `dir` once joined: a payload must not be able to write anywhere else. */
function inside(dir: string, path: string) {
  const joined = normalize(join(dir, path))
  const rel = relative(dir, joined)
  return rel !== '' && !rel.startsWith('..') && !rel.includes(':')
}

/** Writes the files named by `only` (or all) under `dir`. `onFile` hears each file once it is written, with the bytes done and the total. */
export async function unpack(blob: Uint8Array, dir: string, onFile?: (path: string, done: number, total: number) => void | Promise<void>, only?: (path: string) => boolean) {
  const { list, start } = entries(blob)
  const chosen = list.filter(entry => (only ? only(entry.path) : true))
  const total = chosen.reduce((sum, entry) => sum + entry.size, 0)
  let done = 0
  for (const entry of chosen) {
    if (!inside(dir, entry.path)) throw new Error(`The installer carries a file outside its folder: ${entry.path}`)
    const bytes = inflateSync(blob.subarray(start + entry.offset, start + entry.offset + entry.packed))
    const target = join(dir, entry.path)
    ensureDir(dirname(target))
    writeFileSync(target, bytes)
    done += entry.size
    await onFile?.(entry.path, done, total)
  }
}
