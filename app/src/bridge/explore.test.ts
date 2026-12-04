// Shared projects from TypeScript. Nothing here opens the page: that would read the keychain and call the service.
import { expect, test } from 'bun:test'
import { explore } from './index'

test('a change that shows a project to others asks first, and nothing is sent without a yes', async () => {
  const shared = explore()
  expect(shared.page().connected).toBe(false)
  expect(shared.question({ do: 'publish' })?.yes).toBe('Publish')
  expect(shared.question({ do: 'acceptOwnership' })).toBeNull()
  expect(shared.run({ call: 'act', action: { do: 'publish' }, confirmed: false })).rejects.toThrow('Confirm it first')
})

test('an address without https is refused and the token is not repeated', async () => {
  const page = await explore().run({ call: 'connect', address: 'http://hub.example.com', token: 'sample-token' })
  expect(page.problem).toStartWith('Use https://')
  expect(JSON.stringify(page)).not.toContain('sample-token')
})
