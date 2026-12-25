// The picked commit: what it says, who made it, its files, and the diff of one of them.
import { useMemo } from 'react'
import { copyText, type GitDetails } from '../../../bridge'
import { IconButton, PressButton } from '../../../ui/button'
import { Checkbox, Choice } from '../../../ui/controls'
import { step } from '../../../ui/diffFiles'
import { fill } from '../../../ui/layout'
import { Menu } from '../../../ui/menu'
import { Nothing } from '../../../ui/panes'
import { Patch, type PatchExtras } from '../../../ui/patch'
import type { Outgoing } from '../../../ui/send'
import { Text } from '../../../ui/text'
import { useLook } from '../../../ui/theme'
import { Counts, FileRow } from '../../changes/parts'
import { readable } from '../../../ui/names'
import { Refs } from './Refs'
import type { HistoryState, HistoryStore } from './store'
import { momentWords } from './when'

/** Where git keeps each kind of name. */
const FOLDER = { head: 'heads', branch: 'heads', remote: 'remotes', tag: 'tags' } as const

const short = (oid: string) => oid.slice(0, 8)

/** The note that stands in for a diff with no lines in it. */
export function emptyWords(patch: string, ignoreSpace: boolean): string | null {
  if (patch.includes('\n@@ ')) return null
  if (/^(Binary files|GIT binary patch)/m.test(patch)) return 'This is a binary file, so there are no lines to show.'
  if (ignoreSpace) return 'Only spaces changed here.'
  return 'No line changed: the file was only added empty, renamed, or given another mode.'
}

function About({ details, state, store }: { details: GitDetails; state: HistoryState; store: HistoryStore }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, maxHeight: 220, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong, paddingLeft: 16, paddingRight: 16, paddingBottom: 10 }}>
      <Text testId="commit-subject" size="lg" weight={600}>{details.subject || 'No message'}</Text>
      <Text size="xs" tone="muted">{`${details.author} · ${momentWords(details.at)}`}</Text>
      {details.committer && <Text size="xs" tone="subtle">{`Committed by ${details.committer} · ${momentWords(details.committedAt)}`}</Text>}
      {details.body && <Text testId="commit-body" tone="muted">{details.body}</Text>}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6, marginLeft: state.containing === null ? -10 : 0 }}>
        {state.containing === null ? (
          <PressButton testId="containing" kind="quiet" onPress={() => void store.contains()}>Which branches have this?</PressButton>
        ) : state.containing.length === 0 ? (
          <Text size="xs" tone="subtle">On no branch or tag.</Text>
        ) : (
          <Refs refs={state.containing} most={24} onPick={ref => void store.show({ of: 'ref', name: `refs/${FOLDER[ref.kind]}/${ref.name}` })} />
        )}
      </div>
    </div>
  )
}

export function CommitView({ state, store, split, onSplit, onSend }: { state: HistoryState; store: HistoryStore; split: boolean; onSplit: () => void; onSend: (message: Outgoing) => void }) {
  const { colors, scale } = useLook()
  const { details, patch, file } = state
  // The patch is laid out again only when it or the choice of columns changes, not as commits are read behind it.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const extras: PatchExtras = useMemo(() => ({ split, onSplit, flush: true, wrap: state.wrap }), [split, state.wrap])
  if (state.detailsProblem) return <Nothing title="This commit can't be shown" hint={state.detailsProblem} />
  if (!details) return <Nothing title="Reading…" />
  const names = details.files.map(one => one.path)
  const at = file ? names.indexOf(file) : -1
  const added = details.files.reduce((sum, one) => sum + (one.added ?? 0), 0)
  const removed = details.files.reduce((sum, one) => sum + (one.removed ?? 0), 0)
  const note = patch && emptyWords(patch.text, state.ignoreSpace)
  const row = 29 * scale
  return (
    <div testId="commit" style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 6, height: 40 * scale, paddingLeft: 16, paddingRight: 8 }}>
        <Text mono tone="muted" testId="commit-id">{short(details.oid)}</Text>
        <IconButton testId="copy-id" icon="copy" label="Copy the commit's whole id" box={24} glyph={13} onPress={() => void copyText(details.oid)} />
        {details.parents.length > 1 && (
          <Choice testId="parent" value={String(state.against)} onPick={parent => store.compare(Number(parent))} options={details.parents.map((oid, index) => ({ id: String(index), label: `Against ${short(oid)}` }))} />
        )}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Menu
          align="end"
          trigger={(press, open) => <IconButton testId="commit-more" icon="more" label="More on this commit" selected={open} onPress={press} />}
          entries={[
            { id: 'ask-commit', label: 'Ask Vivianne about it…', onPress: () => onSend({ text: `Look at commit ${details.oid} ("${details.subject}") in this repository and explain what it changes and why.`, said: 'Sent.' }) },
            { id: 'copy-message', label: 'Copy the message', onPress: () => void copyText([details.subject, details.body].filter(Boolean).join('\n\n')) },
          ]}
        />
        <IconButton testId="commit-close" icon="close" label="Close the commit" onPress={() => store.pick(null)} />
      </div>
      <About details={details} state={state} store={store} />
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, paddingLeft: 16, paddingRight: 16, paddingBottom: 4 }}>
        <Text size="xs" weight={600} tone="subtle">{details.count === 1 ? '1 file' : `${details.count.toLocaleString('en')} files${details.count > names.length ? `, the first ${names.length.toLocaleString('en')} shown` : ''}`}</Text>
        <Counts added={added} removed={removed} />
      </div>
      {names.length === 0 ? (
        <Nothing title="No file changed" />
      ) : (
        <>
          <virtual-list testId="commit-files" estimatedItemHeight={row} style={{ display: 'flex', width: '100%', flexShrink: 0, height: Math.min(names.length, 6) * row, scrollbarColor: colors.hairlineStrong }}>
            {details.files.map((one, index) => (
              <FileRow key={one.path} testId={`file-${index}`} mark={one.mark} path={readable(one.path)} note={one.from ? `was ${readable(one.from)}` : undefined} added={one.added} removed={one.removed} selected={one.path === file} onPress={() => store.open(one.path)} />
            ))}
          </virtual-list>
          <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', flexShrink: 0, gap: 12, minHeight: 40 * scale, paddingLeft: 16, paddingRight: 8 }}>
            <Checkbox testId="whole" on={state.whole} text="Whole file" label="Show the whole file around the changes" onChange={() => store.toggle('whole')} />
            <Checkbox testId="ignore-space" on={state.ignoreSpace} text="Leave out spaces" label="Leave out changes of spaces only" onChange={() => store.toggle('ignoreSpace')} />
            <Checkbox testId="wrap" on={state.wrap} text="Wrap lines" label="Break long lines instead of scrolling sideways" onChange={() => store.toggle('wrap')} />
            <div style={{ display: 'flex', flexGrow: 1 }} />
            {names.length > 1 && (
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
                <Text size="xs" tone="subtle">{`${at + 1} of ${names.length}`}</Text>
                <PressButton testId="file-previous" kind="quiet" label="Previous file" onPress={() => store.open(step(names, file, -1) ?? names[0]!)}>Previous</PressButton>
                <PressButton testId="file-next" kind="quiet" label="Next file" onPress={() => store.open(step(names, file, 1) ?? names[0]!)}>Next</PressButton>
              </div>
            )}
          </div>
          {patch?.cut && <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 16, paddingBottom: 6 }}><Text testId="cut" size="xs" tone="muted">This diff is long: only its first part is shown.</Text></div>}
          {state.patchProblem ? <Nothing title="This file can't be shown" hint={state.patchProblem} /> : !patch ? <Nothing title="Reading…" /> : note ? <Nothing title={note} /> : (
            <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
              <Patch key={`${details.oid} ${state.against} ${file}`} testId="diff" patch={patch.text} scroll extras={extras} />
            </div>
          )}
        </>
      )}
    </div>
  )
}
