// A reply, drawn as markdown and readable by a screen reader. Its fenced code is drawn apart, as a card with the
// language over it and colour in it (`CodeCard`); its lists and tables are drawn by hand (`Lists`, `Tables`); the rest is
// the library's markdown, set in the conversation's type (`ui/typeset.ts`) and in colours that hold their contrast.
import { memo } from 'react'
import { CodeCard } from '../../ui/code'
import { blocks } from './blocks'
import { type Face, useMarkdownLook } from './Inline'
import { List } from './Lists'
import { plain } from './plain'
import { Table } from './Tables'

/** Paragraphs and headings: the library's markdown, in General Sans (`reads`) or Quicksand (`labels`). */
function Words({ text, face }: { text: string; face: Face }) {
  const { theme } = useMarkdownLook(face)
  return <markdown source={text} theme={theme} />
}

export const Reply = memo(function Reply({ source }: { source: string }) {
  const { metrics } = useMarkdownLook()
  return (
    <div role="document" aria-label={plain(source)} style={{ display: 'flex', flexDirection: 'column', gap: metrics.mdBlockGap, minWidth: 0 }}>
      {blocks(source).map((block, at) => {
        switch (block.kind) {
          case 'code':
            return <CodeCard key={at} code={block.text} lang={block.lang} />
          case 'list':
            return <List key={at} source={block.text} />
          case 'table':
            return <Table key={at} source={block.text} />
          case 'heading':
            return <Words key={at} text={block.text} face="labels" />
          default:
            return <Words key={at} text={block.text} face="reads" />
        }
      })}
    </div>
  )
})
