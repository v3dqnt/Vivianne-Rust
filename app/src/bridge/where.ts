// Where the app's own files are: the `app` folder when it runs from source (`bun run start`), and the folder the program
// is in when it was compiled into one exe (`bun run package`), where `native/` lies beside it.
import { basename, dirname, join, resolve } from 'node:path'

/** Whether this is the compiled program and not Bun running the source. */
export const compiled = !/^bun(-debug)?(\.exe)?$/i.test(basename(process.execPath))

/** The folder that holds `native/`. The installer unpacks its two native files into a folder of its own and says so here. */
export const appRoot = process.env.VIV_APP_ROOT ?? (compiled ? dirname(process.execPath) : resolve(import.meta.dir, '..', '..'))

export const native = (file: string) => join(appRoot, 'native', file)
