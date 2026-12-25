// Runs inside each frame of a page, in the extension's own world: the page cannot see or change any of it.
// It reads the page and acts on it, and it is where a password, card or identity field is kept out of reach.
// Every check is made on the element itself at the moment of acting, never on what the caller says it is.
(() => {
  if (globalThis.viv) return
  const refs = new Map()
  // Once a field has held a secret it stays one, even if "show password" turns it into plain text.
  const secrets = new WeakSet()

  const words = el => [el.name, el.id, el.getAttribute('aria-label'), el.placeholder, el.labels?.[0]?.innerText].filter(Boolean).join(' ').toLowerCase()
  const isField = el => ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName) || el.isContentEditable

  function kindOf(el) {
    if (!isField(el)) return null
    const type = (el.getAttribute('type') || '').toLowerCase()
    const auto = (el.getAttribute('autocomplete') || '').toLowerCase()
    const text = words(el)
    if (/\bcc-/.test(auto) || /card.?(number|no\b)|credit.?card|debit.?card|\bcvv|\bcvc|security.?code|card.?holder|name.?on.?card|\bexpiry|expiration.?date|\bupi\b|\biban\b|routing.?number|account.?number|sort.?code/.test(text)) return 'payment'
    if (type === 'password' || /password|one-time-code/.test(auto) || /\bpassw|\bpasscode|\botp\b|one.?time.?(code|password)|verification.?code|2fa|\bpin\b/.test(text)) return 'sign-in'
    if (/\bssn\b|social.?security|passport|tax.?id|aadhaar|aadhar|\bpan\b.?(number|card)|driving.?licen|driver.?s?.?licen/.test(text)) return 'identity'
    return secrets.has(el) ? 'sign-in' : null
  }
  function sensitive(el) {
    const kind = kindOf(el)
    if (kind) secrets.add(el)
    return kind
  }

  function visible(el) {
    const box = el.getBoundingClientRect()
    if (box.width < 2 || box.height < 2) return false
    const style = getComputedStyle(el)
    return style.visibility !== 'hidden' && style.display !== 'none' && style.opacity !== '0'
  }

  // Open shadow roots too: many sign-in and checkout widgets are built inside one.
  function* all(selector, root = document) {
    for (const el of root.querySelectorAll('*')) {
      if (el.matches(selector)) yield el
      if (el.shadowRoot) yield* all(selector, el.shadowRoot)
    }
  }

  /** The kinds of private form this frame shows now. */
  const forms = () => [...new Set([...all('input,textarea,select')].filter(visible).map(sensitive).filter(Boolean))]

  const label = el => (el.getAttribute('aria-label') || el.labels?.[0]?.innerText || el.placeholder || el.innerText || (['button', 'submit', 'reset'].includes(el.type) ? el.value : '') || el.title || el.alt || (isField(el) && el.name) || '').replace(/\s+/g, ' ').trim()

  const PAYS = /^(pay\b|place (your |my )?order|buy( it)? now|order now|(complete|finish|confirm)( your| my)? (purchase|order|payment|booking)|confirm (and|&) pay|submit (order|payment)|subscribe|start (my |your )?(subscription|membership)|donate|send money|transfer\b|proceed to pay)/i
  const SENDS = /sign.?in|log.?in|sign.?up|register|create.*account|continue|submit|next|verify|confirm|save|unlock|start|finish|done|complete|agree/i

  /**
   * The kind of step this would take that only the person may, or null. `framed` is the private forms in the page's
   * frames: a card field often sits in a frame of its own while the button that pays is outside it.
   */
  function theirs(el, framed) {
    const button = el.closest('button,input,a,[role=button]') ?? el
    const says = label(button)
    if (PAYS.test(says)) return 'payment'
    const form = button.closest('form')
    const sends = button.tagName === 'BUTTON' ? button.type === 'submit' : ['submit', 'image'].includes(button.type)
    if (form && sends) {
      const kind = [...form.elements].filter(visible).map(sensitive).find(Boolean)
      if (kind ?? framed[0]) return kind ?? framed[0]
    }
    // A form built without <form>: a sending button beside a private field.
    if (!(button.tagName === 'A' && button.href) && SENDS.test(says)) return forms()[0] ?? framed[0] ?? null
    return null
  }

  const ROLE = { A: 'link', BUTTON: 'button', TEXTAREA: 'textbox', SELECT: 'combobox', SUMMARY: 'button' }
  function role(el) {
    if (el.getAttribute('role')) return el.getAttribute('role')
    if (/^H[1-6]$/.test(el.tagName)) return 'heading'
    if (el.tagName === 'INPUT') return ['checkbox', 'radio'].includes(el.type) ? el.type : ['button', 'submit', 'reset', 'image'].includes(el.type) ? 'button' : 'textbox'
    return ROLE[el.tagName] ?? (el.isContentEditable ? 'textbox' : el.tagName.toLowerCase())
  }

  const SHOWN = 'a[href],button,input:not([type=hidden]),textarea,select,summary,h1,h2,h3,[role=button],[role=link],[role=tab],[role=menuitem],[role=checkbox],[role=option],[role=switch],[role=combobox],[role=textbox],[contenteditable=""],[contenteditable=true]'

  function snapshot(prefix, limit) {
    refs.clear()
    const lines = []
    let cut = false
    for (const el of all(SHOWN)) {
      if (!visible(el)) continue
      if (lines.length >= limit) { cut = true; break }
      const kind = role(el)
      const name = label(el).slice(0, 120)
      if (kind === 'heading') { if (name) lines.push(`# ${name}`); continue }
      const ref = `${prefix}e${refs.size + 1}`
      refs.set(ref, new WeakRef(el))
      let line = `- ${kind} "${name}" [ref=${ref}]`
      const secret = sensitive(el)
      if (secret) line += ` (${secret}: the person fills this)`
      else if (el.tagName === 'SELECT') line += ` = "${el.selectedOptions[0]?.text ?? ''}" of ${[...el.options].slice(0, 12).map(o => o.text).join(' | ')}`
      else if (kind === 'textbox' && el.value) line += ` = "${String(el.value).slice(0, 80)}"`
      if (el.checked) line += ' checked'
      if (el.disabled) line += ' disabled'
      lines.push(line)
    }
    return { lines, cut, forms: forms() }
  }

  function find(ref) {
    const el = refs.get(ref)?.deref()
    if (!el?.isConnected) throw new Error(`There is no element ${ref} now. Take a new snapshot.`)
    el.scrollIntoView({ block: 'center', behavior: 'instant' })
    return el
  }

  function click(ref, framed) {
    const el = find(ref)
    const kind = theirs(el, framed)
    if (kind) return { theirs: kind }
    const link = el.closest('a[href]')
    // A page's script may not open a window by itself, so the extension opens it.
    if (link?.target === '_blank' && /^https?:/.test(link.href)) return { open: link.href }
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup']) {
      const Kind = type.startsWith('pointer') ? PointerEvent : MouseEvent
      el.dispatchEvent(new Kind(type, { bubbles: true, cancelable: true, composed: true, button: 0 }))
    }
    if (isField(el)) el.focus()
    el.click()
    return { did: `Clicked ${ref}` }
  }

  function changed(el) {
    el.dispatchEvent(new Event('input', { bubbles: true, composed: true }))
    el.dispatchEvent(new Event('change', { bubbles: true, composed: true }))
  }

  function fill(ref, text) {
    const el = find(ref)
    const kind = sensitive(el)
    if (kind) return { theirs: kind }
    el.focus()
    if (el.isContentEditable) {
      getSelection().selectAllChildren(el)
      document.execCommand('insertText', false, text)
    } else if (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && !['file', 'checkbox', 'radio', 'submit', 'button', 'image', 'reset', 'hidden'].includes(el.type))) {
      // The element's own setter, so frameworks that watch the value notice.
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value').set.call(el, text)
      changed(el)
    } else throw new Error(`${ref} does not take text`)
    return { did: `Filled ${ref}` }
  }

  function select(ref, value) {
    const el = find(ref)
    const kind = sensitive(el)
    if (kind) return { theirs: kind }
    const option = [...(el.options ?? [])].find(o => o.value === value || o.text.trim() === value)
    if (!option) throw new Error(`${ref} has no option "${value}"`)
    el.value = option.value
    changed(el)
    return { did: `Chose ${option.text.trim()}` }
  }

  const KEYS = ['Enter', 'Escape', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End']
  function press(key, ref, framed) {
    if (!KEYS.includes(key)) throw new Error(`Only these keys can be pressed: ${KEYS.join(', ')}. Use fill for text.`)
    const el = ref ? find(ref) : (document.activeElement ?? document.body)
    const kind = sensitive(el)
    if (kind) return { theirs: kind }
    const form = key === 'Enter' && el.tagName === 'INPUT' ? el.form : null
    if (key === 'Enter') {
      const held = (form ? [...form.elements].filter(visible).map(sensitive).find(Boolean) : null) ?? theirs(form?.querySelector('[type=submit],button:not([type])') ?? el, framed)
      if (held) return { theirs: held }
    }
    const go = el.dispatchEvent(new KeyboardEvent('keydown', { key, code: key, bubbles: true, cancelable: true, composed: true }))
    el.dispatchEvent(new KeyboardEvent('keyup', { key, code: key, bubbles: true, composed: true }))
    if (go && form) form.requestSubmit()
    return { did: `Pressed ${key}` }
  }

  function search(query) {
    const hits = []
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    while (hits.length < 20 && walk.nextNode()) {
      const text = walk.currentNode.textContent
      const at = text.toLowerCase().indexOf(query.toLowerCase())
      if (at >= 0 && walk.currentNode.parentElement && visible(walk.currentNode.parentElement)) hits.push(text.slice(Math.max(0, at - 80), at + query.length + 80).replace(/\s+/g, ' ').trim())
    }
    return hits
  }

  globalThis.viv = {
    snapshot, click, fill, select, press, search, forms,
    text: () => (document.body?.innerText ?? '').slice(0, 40000),
    scroll: way => { scrollBy({ top: (way === 'up' ? -0.8 : 0.8) * innerHeight, behavior: 'instant' }); return { did: `Scrolled ${way}` } },
  }
})()
