// What the compiled program starts at. The window library finds its native file by a name that a compiled program
// cannot look up, so it is told where the file lies before anything loads it; then the app starts as `main.tsx` does.
import { join } from 'node:path'
import { appRoot, compiled } from './bridge/where'

if (compiled && !process.env.NAPI_RS_NATIVE_LIBRARY_PATH) process.env.NAPI_RS_NATIVE_LIBRARY_PATH = join(appRoot, 'native', 'gpuix-native.win32-x64-msvc.node')
await import('./main')
