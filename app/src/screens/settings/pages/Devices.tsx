// The phone and this computer: whether the phone can send work here, whether conversations are the same on both, and
// every other device signed in to the account. A device that is off stays in its list and says when it was last on.
import { useState } from 'react'
import type { DevicesPage as Page } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Switch, useConfirm } from '../../../ui/controls'
import { Icon, type IconName } from '../../../ui/icon'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import { useLook } from '../../../ui/theme'
import type { PageProps } from '../backend'
import { Item, Lists, Section } from '../List'
import { SignInGate } from './SignInGate'

/** How often the page is looked at again while it shows: a phone that signs in appears by itself. */
const LOOK_EVERY = 5000

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

/** How long ago, in the words a person would use. */
export function ago(then: number, now = Date.now()): string {
  const past = Math.max(0, now - then)
  const of = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'} ago`
  if (past < MINUTE) return 'just now'
  if (past < HOUR) return of(Math.floor(past / MINUTE), 'minute')
  if (past < DAY) return of(Math.floor(past / HOUR), 'hour')
  if (past < 14 * DAY) return of(Math.floor(past / DAY), 'day')
  return new Date(then).toLocaleDateString('en', { day: 'numeric', month: 'short', year: 'numeric' })
}

/** What a device is, with a dot on its corner that is lit while it is on. The words beside it say the same. A phone
 * has no dot: the service does not know whether it is on. */
function Device({ icon, on }: { icon: IconName; on?: boolean }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', position: 'relative', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 34, height: 34, borderRadius: 10, backgroundColor: colors.surface2 }}>
      <Icon name={icon} color={on === false ? colors.inkSubtle : colors.ink} size={18} />
      {on !== undefined && <div style={{ display: 'flex', position: 'absolute', right: -2, bottom: -2, width: 11, height: 11, borderRadius: 6, padding: 2, backgroundColor: colors.surface1 }}>
        <div style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: on ? colors.success : colors.inkSubtle }} />
      </div>}
    </div>
  )
}

function standing({ works, state, doing }: Page['computer'], phones: Page['phones']): string {
  if (!works) return 'Your phone shows it as offline and cannot send it work'
  if (state === 'away') return 'The service does not answer. Trying again.'
  if (state === 'connecting') return 'Connecting'
  if (doing) return `Working on “${doing}” from your phone`
  return phones.length > 0 && !phones.some(phone => phone.allowed) ? 'Online. Allow your phone below to send it work.' : 'Online. Send it work from your phone.'
}

/** A phone's line. The name is what the phone calls itself, so when it signed in is said too before it is allowed. */
export function phoneSays({ allowed, wants, since }: Page['phones'][number]): string {
  if (allowed) return `Signed in ${ago(since)}`
  return `${wants ? `Wants to start “${wants}”` : 'Cannot start work here yet'}. Signed in ${ago(since)}. Allow it only if it is yours.`
}

export function DevicesPage({ api }: PageProps) {
  return <SignInGate api={api}>{({ shown }) => <Devices api={api} who={shown} />}</SignInGate>
}

function Devices({ api, who }: { api: PageProps['api']; who: string | null }) {
  const of = useResource(() => api.devices.page(), '', LOOK_EVERY, 'devices')
  const confirm = useConfirm()
  // Why the last yes to a phone failed, said on that phone's line.
  const [refused, setRefused] = useState<{ id: string; why: string } | null>(null)
  return (
    <>
      <Read of={of}>
        {({ computer, sync, phones, others }) => (
          <Lists>
            <Section title="This computer" note="What your phone can do here">
              <Item
                mark={<Device icon="monitor" on={computer.works && computer.state === 'online'} />}
                title={computer.name}
                detail={standing(computer, phones)}
              />
              <Item title="Take work from my phone" detail="What it needs to ask, it asks on your phone and here" end={
                <Switch testId="phone-work" label="Take work from my phone" on={computer.works} onChange={on => void of.run('Saving', () => api.devices.setWorks(on))} />
              } />
              <Item
                title="Same conversations everywhere"
                detail={!sync.on ? 'Conversations and memory stay on this computer' : (sync.problem ?? (sync.last ? `Last compared ${ago(sync.last)}` : 'Not compared yet'))}
                end={
                  <>
                    {sync.on && <PressButton testId="sync-now" kind="quiet" onPress={() => void of.run('Syncing', () => api.devices.syncNow())}>Sync now</PressButton>}
                    <Switch testId="sync-on" label="Same conversations everywhere" on={sync.on} onChange={on => void of.run('Saving', () => api.devices.setSync(on))} />
                  </>
                }
              />
            </Section>
            <Section title="Phones" note="A phone can send work here once you allow it">
              {[...phones].sort((a, b) => Number(a.allowed) - Number(b.allowed)).map(phone => (
                <Item
                  key={phone.id}
                  mark={<Device icon="phone" />}
                  title={phone.name}
                  detail={refused?.id === phone.id ? refused.why : phoneSays(phone)}
                  end={
                    <>
                      {!phone.allowed && <PressButton testId={`allow-${phone.id}`} kind="primary" label={`Allow ${phone.name}`} onPress={() => void of.run('Allowing', async () => {
                        setRefused(null)
                        try { await api.devices.allow(phone.id) } catch (error) {
                          setRefused({ id: phone.id, why: error instanceof Error ? error.message : String(error) })
                          throw error
                        }
                      })}>Allow</PressButton>}
                      <PressButton testId={`remove-${phone.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${phone.name}?`, detail: 'Your computers will take no more work from it. To use it again, sign out and in on that phone.', yes: 'Remove', go: () => void of.run('Removing', () => api.devices.remove(phone.id)) })}>Remove</PressButton>
                    </>
                  }
                />
              ))}
              {phones.length === 0 && <NoPhone who={who} />}
            </Section>
            {others.length > 0 && (
              <Section title="Other computers" note="Your phone can send work to these too">
                {others.map(other => (
                  <Item
                    key={other.id}
                    mark={<Device icon={other.cloud ? 'cloud' : 'monitor'} on={other.live} />}
                    title={other.name}
                    detail={`${other.cloud ? 'Cloud computer. ' : ''}${other.live ? 'Online' : `Offline. Last on ${ago(other.seen)}`}`}
                  />
                ))}
              </Section>
            )}
          </Lists>
        )}
      </Read>
      {confirm.box}
    </>
  )
}

function NoPhone({ who }: { who: string | null }) {
  const { colors } = useLook()
  return (
    <div testId="no-phone" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, gap: 6, padding: 28 }}>
      <Icon name="phone" color={colors.inkSubtle} size={26} />
      <Text weight={500}>No phone yet</Text>
      <Text size="sm" tone="subtle">{`Open Superbot on your phone and sign in${who ? ` as ${who}` : ''}. It appears here by itself.`}</Text>
    </div>
  )
}
