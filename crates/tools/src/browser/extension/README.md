# extension

The Chrome extension that lets Vivianne work in the person's own browser. The app writes these files, and a secret of its own (`pair.json`), to `~/.viv/browser/extension`; the person loads that folder once from the browser's extensions page (Developer mode, Load unpacked).

- `background.js`: the connection to the app (both sides prove they hold the secret), which tabs are Vivianne's, and the tools.
- `page.js`: runs in every frame. Reads the page and acts on it. Sign-in, payment and identity fields are never read or typed into, and the button that sends such a form is the person's to press.
- `popup.html`, `popup.js`: share the tab in front, or stop.

It acts with page events, not Chrome's debugger, so it asks for less and shows no banner. A site that takes only real mouse and key events (a drawing canvas, some editors) will not react.
