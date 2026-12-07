// Your profile as others will see it: the banner and picture, your name and bio, then grouped lists of what is yours.
// Links, connected accounts, contributions and achievements have nothing behind them yet: each says so.
import { memo } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import type { PictureKind } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Keep } from '../../../ui/controls'
import { Icon, type IconName } from '../../../ui/icon'
import { Item, Mark, Section, Soon } from '../List'
import { SignInGate } from './SignInGate'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import { radius, useLook } from '../../../ui/theme'
import type { PageProps } from '../backend'

const BANNER = 148
const FACE = 96

const ACCOUNTS: { id: string; name: string; color: string; icon: IconName; about: string }[] = [
  { id: 'github', name: 'GitHub', color: '#444c56', icon: 'github', about: 'Repositories and contributions' },
  { id: 'leetcode', name: 'LeetCode', color: '#e8930c', icon: 'leetcode', about: 'Problems solved and contest rating' },
  { id: 'kaggle', name: 'Kaggle', color: '#1fa8e0', icon: 'kaggle', about: 'Competitions, notebooks and datasets' },
]

const ACHIEVEMENTS: { name: string; about: string; icon: IconName }[] = [
  { name: 'First thread', about: 'Start a conversation', icon: 'chatBubble' },
  { name: 'Shipped', about: 'Land a change the agent made', icon: 'rocket' },
  { name: 'Collaborator', about: 'Join someone’s project', icon: 'pair' },
  { name: 'Open door', about: 'Share a project', icon: 'share' },
  { name: 'Regular', about: 'Seven days in a row', icon: 'calendar' },
  { name: 'Centurion', about: 'A hundred threads', icon: 'trophy' },
]

/** One achievement's tile. Memoised, so a change elsewhere on the page does not draw it again. */
const Badge = memo(function Badge({ badge }: { badge: (typeof ACHIEVEMENTS)[number] }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 6, width: '32.6%', paddingTop: 16, paddingBottom: 14, paddingLeft: 8, paddingRight: 8, borderRadius: radius.composer - 4, backgroundColor: colors.surface2 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 40, height: 40, borderRadius: 20, backgroundColor: colors.surface3 }}>
        <Icon name={badge.icon} color={colors.inkSubtle} size={18} />
      </div>
      <text style={{ width: '100%', textAlign: 'center', color: colors.inkMuted, fontSize: 13 * scale, fontWeight: 600 }}>{badge.name}</text>
      <text style={{ width: '100%', textAlign: 'center', color: colors.inkSubtle, fontSize: 11 * scale }}>{badge.about}</text>
    </div>
  )
})

/** The Account page: the sign-in door first, the profile only once signed in. */
export function AccountPage({ api, folder }: PageProps) {
  return (
    <SignInGate api={api}>
      {({ shown, signOut, push }) => <Profile api={api} folder={folder} shown={shown} signOut={signOut} push={push} />}
    </SignInGate>
  )
}

function Profile({ api, shown, signOut, push }: PageProps & { shown: string | null; signOut: () => void; push: () => Promise<void> }) {
  const { colors, scale } = useLook()
  const of = useResource(() => api.profile.page())
  const renderer = useGpuixRequired()
  // The picture is kept whole, centred: the largest frame that fits its shape.
  const pick = (which: PictureKind) =>
    of.run('Reading the picture', async () => {
      const [path] = (await renderer.promptForPaths?.({ files: true })) ?? []
      if (!path) return
      const picture = api.profile.check(which, path)
      await api.profile.keep(which, path, 1, picture.width / 2, picture.height / 2)
      // The account gets the new picture too, so the website shows it.
      await push()
    })
  return (
    <Read of={of}>
      {profile => (
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 28 }}>
          {/* The header: the banner, your picture centred on its edge, your name and bio under it. */}
          <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
            {/* Banner and picture share one box of fixed height; the picture sits absolutely on the banner's lower edge. */}
            <div style={{ display: 'flex', position: 'relative', flexShrink: 0, height: BANNER + FACE / 2 + 5 }}>
            <div testId="account-banner" style={{ display: 'flex', position: 'absolute', top: 0, left: 0, right: 0, height: BANNER, borderRadius: radius.composer, overflow: 'hidden', backgroundColor: colors.surface2 }}>
              {profile.banner && <img src={profile.banner} objectFit="cover" style={{ width: '100%', height: BANNER, borderRadius: radius.composer }} />}
            </div>
            <div style={{ display: 'flex', position: 'absolute', top: BANNER - FACE / 2 - 5, left: 0, right: 0, justifyContent: 'center' }}>
            <div style={{ display: 'flex', flexShrink: 0, padding: 5, borderRadius: FACE / 2 + 5, backgroundColor: colors.canvas }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: FACE, height: FACE, borderRadius: FACE / 2, backgroundColor: colors.surface3 }}>
                {profile.avatar ? <img src={profile.avatar} objectFit="cover" style={{ width: FACE, height: FACE, borderRadius: FACE / 2 }} /> : <text style={{ color: colors.ink, fontSize: 32 * scale, fontWeight: 600 }}>{profile.initials}</text>}
              </div>
            </div>
            </div>
            </div>
            <div style={{ display: 'flex', flexShrink: 0, alignSelf: 'center', marginTop: 12 }}><text style={{ color: colors.ink, fontSize: 26 * scale, fontWeight: 700 }}>{profile.name || 'Your name'}</text></div>
            <div style={{ display: 'flex', flexShrink: 0, alignSelf: 'center', marginTop: 4 }}><Text size="sm" tone="subtle">{profile.bio || 'No bio yet.'}</Text></div>
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', justifyContent: 'center', flexShrink: 0, gap: 8, marginTop: 16 }}>
              <PressButton testId="avatar" onPress={() => void pick('avatar')}>{profile.avatar ? 'Change picture' : 'Add a picture'}</PressButton>
              <PressButton testId="banner" onPress={() => void pick('banner')}>{profile.banner ? 'Change banner' : 'Add a banner'}</PressButton>
              {(profile.avatar || profile.banner) && (
                <PressButton testId="clear-pictures" kind="quiet" onPress={() => void of.run('Removing', async () => { api.profile.clearPictures(); await push() })}>Remove both</PressButton>
              )}
            </div>
          </div>

          <Section title="Signed in">
            <Item mark={<Mark color="#3f8f5f" icon="user" />} title={shown ?? 'Signed in'} detail="Your Vivianne account" end={<PressButton testId="sign-out" onPress={signOut}>Sign out</PressButton>} />
          </Section>

          <Section title="Profile">
            <Item mark={<Mark color="#5e6ad2" icon="user" />} title="Name" detail={`Initials ${profile.initials}`} end={<Keep key={profile.name} testId="profile-name" label="Name" initial={profile.name} action="Save" onKeep={name => void of.run('Saving', async () => { api.profile.setName(name); await push() })} />} />
            <Item mark={<Mark color="#3f8f5f" icon="pencil" />} title="Bio" detail="A line or two about you" end={<Keep key={profile.bio} testId="profile-bio" label="Bio" initial={profile.bio} action="Save" width={360} onKeep={bio => void of.run('Saving', async () => { api.profile.setBio(bio); await push() })} />} />
            <Item mark={<Mark color="#c2573a" icon="link" />} title="Links" detail="Your site, socials, portfolio" end={<Soon />} />
          </Section>

          <Section title="Connected accounts" note="Show what you have built elsewhere">
            {ACCOUNTS.map(account => (
              <Item key={account.id} mark={<Mark color={account.color} icon={account.icon} />} title={account.name} detail={account.about} end={<Soon />} />
            ))}
          </Section>

          <Section title="Contributions" note="To other people’s Vivianne projects">
            <Item mark={<Mark color="#6b7280" icon="changes" />} title="No contributions yet" detail="Changes you land in shared projects are listed here" end={<Soon />} />
          </Section>

          <Section title="Achievements" note={`0 of ${ACHIEVEMENTS.length}`}>
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4, flexShrink: 0 }}>
              {ACHIEVEMENTS.map(badge => <Badge key={badge.name} badge={badge} />)}
            </div>
          </Section>
        </div>
      )}
    </Read>
  )
}
