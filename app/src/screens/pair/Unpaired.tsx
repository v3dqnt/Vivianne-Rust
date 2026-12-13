// Before a project is shared: invite someone with a link, or join with one. Swapping codes by hand stays, folded away,
// for a partner on the old app. What a pasted link says is checked and shown before anything is joined.
import { span } from '../../ui/grid'
import { useState, type ReactNode } from 'react'
import type { InviteOffer, Pairing } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Members } from './Members'

const WHAT = 'Work on one project from two machines, each with your own agent. Each agent hears what the other did, the code is kept in step, and you can talk here. The machines connect directly; nothing goes through a server.'

const left = (expires: number) => {
  const hours = Math.round((expires * 1000 - Date.now()) / 3_600_000)
  return hours >= 1 ? `${hours} h left` : 'less than an hour left'
}

function Card({ icon, title, hint, children }: { icon: 'share' | 'link'; title: string; hint: string; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 12, padding: 18, borderRadius: radius.surface, backgroundColor: colors.surface2 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10 }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 30, height: 30, borderRadius: radius.control, backgroundColor: colors.surface3 }}>
          <Icon name={icon} color={colors.inkMuted} size={15} />
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0 }}>
          <Text weight={600}>{title}</Text>
          <Text size="xs" tone="subtle">{hint}</Text>
        </div>
      </div>
      {children}
    </div>
  )
}

export function Unpaired({ page, opened, copy, invite, revoke, preview, join, pair }: {
  page: Pairing
  /** An invitation link the app was opened with. */
  opened?: string
  copy: (text: string) => void
  invite: (name: string) => void
  revoke: (id: string) => void
  preview: (link: string) => { ok: InviteOffer } | { problem: string }
  join: (name: string, link: string) => void
  pair: (name: string, code: string, remote: string) => void
}) {
  const { colors, scale } = useLook()
  const [name, setName] = useState('')
  const [link, setLink] = useState(opened ?? '')
  const [byCode, setByCode] = useState(false)
  const [code, setCode] = useState('')
  const [remote, setRemote] = useState('')
  const offer = link.trim() ? preview(link) : null
  const ready = page.myCode !== null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, maxWidth: span(6), gap: 16, paddingTop: 8 }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
        <Text size="lg" weight={600}>{`Work on ${page.project || 'this project'} together`}</Text>
        <Text tone="muted">{WHAT}</Text>
      </div>
      <Field testId="pair-name" label="Your name" value={name} placeholder="Your name, as the other person sees it (optional)" onChange={setName} />
      <Members members={page.members} />
      {!ready && <Text tone="muted">Starting multiplayer… it needs a network connection.</Text>}

      <Card icon="share" title="Invite someone" hint="Make a link and send it to them. It works once, for 24 hours.">
        {page.link ? (
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0, paddingLeft: 10, paddingRight: 10, paddingTop: 7, paddingBottom: 7, borderRadius: radius.control, backgroundColor: colors.recess }}>
              <text style={{ color: colors.inkMuted, fontFamily: 'Consolas', fontSize: 12 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{page.link}</text>
            </div>
            <PressButton testId="mp-copy-link" kind="primary" onPress={() => copy(page.link!)}>Copy link</PressButton>
          </div>
        ) : (
          ready && (
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="mp-invite" kind="primary" onPress={() => invite(name.trim())}>Create invitation link</PressButton>
            </div>
          )
        )}
        {page.invites.map(i => (
          <div key={i.id} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <div style={{ display: 'flex', width: 7, height: 7, borderRadius: 4, backgroundColor: colors.success }} />
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text size="sm" tone="muted">{`Waiting for someone to join ${i.project} · ${left(i.expires)}`}</Text>
            </div>
            <PressButton testId={`mp-revoke-${i.id}`} kind="quiet" onPress={() => revoke(i.id)}>Revoke</PressButton>
          </div>
        ))}
        {page.invites.length > 0 && <Text size="xs" tone="subtle">Keep Vivianne open until they join: the link reaches this machine directly.</Text>}
      </Card>

      <Card icon="link" title="Join with an invitation" hint="Paste the link someone sent you.">
        <Field testId="mp-link" label="Invitation link" value={link} placeholder="https://invite.ninesi.xyz/#…" onChange={setLink} />
        {offer && 'problem' in offer && <Text tone="danger">{offer.problem}</Text>}
        {offer && 'ok' in offer && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4, padding: 12, borderRadius: radius.control, backgroundColor: colors.surface1 }}>
            <Text weight={500}>{`${offer.ok.name} invites you to ${offer.ok.project}`}</Text>
            <Text size="xs" tone="subtle">{offer.ok.remote ? `Code is shared through ${offer.ok.remote}` : 'Code is shared over the connection itself'}</Text>
            <Text size="xs" tone="subtle">This folder becomes the shared copy; your agent and theirs will see each other's work.</Text>
            {ready && (
              <div style={{ display: 'flex', flexDirection: 'row', paddingTop: 6 }}>
                <PressButton testId="mp-join" kind="primary" onPress={() => join(name.trim(), link.trim())}>Join</PressButton>
              </div>
            )}
          </div>
        )}
      </Card>

      {page.problem && <Text tone="danger">{page.problem}</Text>}

      <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
        <div style={{ display: 'flex', flexDirection: 'row' }}>
          <PressButton testId="mp-by-code" kind="quiet" onPress={() => setByCode(!byCode)}>{byCode ? 'Hide pairing by code' : 'Pair with a code instead'}</PressButton>
        </div>
        {byCode && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10, paddingLeft: 4 }}>
            <Text size="xs" tone="subtle">For a partner on an older Vivianne: swap codes, each types in the other's.</Text>
            {page.myCode && (
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
                  <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 13 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{page.myCode}</text>
                </div>
                <PressButton testId="pair-copy" onPress={() => copy(page.myCode!)}>Copy</PressButton>
              </div>
            )}
            <Field testId="pair-code" label="Partner's pairing code" value={code} placeholder="Your partner's pairing code" onChange={setCode} />
            <Field testId="pair-remote" label="Shared git remote" value={remote} placeholder="Shared git remote (optional)" onChange={setRemote} />
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="pair" onPress={() => pair(name.trim(), code.trim(), remote.trim())}>Pair and connect</PressButton>
            </div>
          </div>
        )}
      </div>
    </div>
  )
}
