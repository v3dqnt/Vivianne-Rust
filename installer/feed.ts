// Writes `latest-rs.json`, the feed Settings, Updates reads. `bun installer/feed.ts <installer.exe> <installer.exe.minisig> <public url> [notes]`.
// The signature file is made with the release key (`minisign -S -s <key> -m <installer>`), which is kept out of this repository.
import { readFileSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'

const [installer, signature, url, notes = ''] = process.argv.slice(2)
if (!installer || !signature || !url) {
  console.error('Usage: bun installer/feed.ts <installer> <signature file> <public url> [notes]')
  process.exit(2)
}
// The updater only accepts files under the project's own downloads, and a file name that carries the version.
const version = /Vivianne-(\d+\.\d+\.\d+[^-]*)/.exec(basename(installer))?.[1]
if (!version) throw new Error('The installer name should look like Vivianne-1.2.3-setup.exe.')
const feed = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': { url: `${url.replace(/\/$/, '')}/${basename(installer)}`, signature: Buffer.from(readFileSync(signature, 'utf8')).toString('base64') } },
}
const file = join(import.meta.dir, 'out', 'latest-rs.json')
writeFileSync(file, JSON.stringify(feed, null, 2))
console.log(`Wrote ${file}`)
