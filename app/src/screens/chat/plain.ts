// A reply's words without its markdown marks, for a screen reader: GPUIX paints `<markdown>` where Windows cannot
// read it, so the element around it carries the text.

export function plain(markdown: string): string {
  return markdown
    .replace(/^\s*```.*$/gm, '')
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/^\s{0,3}(#{1,6}\s+|>\s?)/gm, '')
    .replace(/(\*\*|__|~~|`)/g, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}
