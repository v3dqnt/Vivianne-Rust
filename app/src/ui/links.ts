// Which addresses a page may open in the browser: only https ones on GitHub or Linear. What GitHub, Linear or a model
// wrote is never trusted to say where a button goes.

const HOSTS = ['github.com', 'linear.app']

/** The address, if it is an https address whose host is exactly GitHub's or Linear's (or `www.` of them). */
export function safeLink(address: string | null | undefined): string | null {
  if (!address) return null
  let url: URL
  try {
    url = new URL(address)
  } catch {
    return null
  }
  const host = url.hostname.replace(/^www\./, '')
  if (url.protocol !== 'https:' || url.username || url.password || url.port || !HOSTS.includes(host)) return null
  return url.href
}
