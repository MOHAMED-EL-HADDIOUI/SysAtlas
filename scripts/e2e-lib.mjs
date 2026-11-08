// Tiny helper shared by e2e scripts: locate an executable on PATH.
import { existsSync } from 'node:fs'
import { delimiter, join } from 'node:path'

export async function which(name) {
  const exts = process.platform === 'win32' ? (process.env.PATHEXT ?? '.EXE;.CMD;.BAT').split(';') : ['']
  for (const dir of (process.env.PATH ?? '').split(delimiter)) {
    for (const ext of exts) {
      const p = join(dir, name + ext)
      if (existsSync(p)) return p
    }
  }
  return null
}
