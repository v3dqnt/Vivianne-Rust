// Text from a repository, made safe to read: what git is asked for keeps the true text.

/** Marks that turn the direction of writing: with them `exe.txt` can be drawn for what is `txt.exe`. */
const TURNS = '\u202a-\u202e\u2066-\u2069'

const HIDDEN = new RegExp(`[\\u0000-\\u001f\\u007f${TURNS}]`, 'g')
const TURNING = new RegExp(`[${TURNS}]`, 'g')

/** A file's or branch's name, each character that would hide or turn it shown as a box. */
export const readable = (name: string) => name.replace(HIDDEN, '\ufffd')

/** The same for source: its tabs and line breaks are kept. */
export const readableCode = (code: string) => code.replace(TURNING, '\ufffd')
