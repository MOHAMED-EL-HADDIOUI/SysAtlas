#!/usr/bin/env node
/**
 * e2e-webdriver.mjs — real desktop interaction E2E for SysAtlas via Tauri's
 * WebDriver server (tauri-driver).
 *
 * It launches the actual application binary, waits for frontend readiness,
 * navigates all 15 sidebar pages, exercises key interactions (process search,
 * theme switch, live monitoring, diagnostics run, snapshot save), asserts
 * visible state after each step, captures screenshots + JS errors on failure,
 * and closes the app gracefully.
 *
 * Usage:
 *   node scripts/e2e-webdriver.mjs <app-binary|AppImage> [--appimage] [--out DIR] [--port N]
 * Env:
 *   TAURI_DRIVER   path to tauri-driver (default: from PATH)
 *   E2E_PORT       driver port (default 4444)
 *   E2E_OUT        artifact dir (default target/e2e)
 *
 * Exit codes: 0 all checks passed; 1 any check failed; 2 setup failure.
 * Requires a display on Linux (run under xvfb-run) and WebKitWebDriver on PATH
 * or via --native-driver. Windows uses WebView2 (no native driver needed).
 * macOS is not supported by tauri-driver (WKWebView) — manual acceptance there.
 */
import { spawn } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { basename, resolve } from 'node:path'
import { which } from './e2e-lib.mjs'

const app = resolve(process.argv[2] ?? '')
const useAppImage = process.argv.includes('--appimage')
const outDir = resolve(process.argv[process.argv.indexOf('--out') + 1] ?? 'target/e2e')
const nativeArgIdx = process.argv.indexOf('--native-driver')
const nativeDriverArg = nativeArgIdx >= 0 ? process.argv[nativeArgIdx + 1] : null
const port = Number(process.env.E2E_PORT ?? 4444)
const base = `http://127.0.0.1:${port}`
const isWin = process.platform === 'win32'
const isMac = process.platform === 'darwin'

if (!app) { console.error('usage: e2e-webdriver.mjs <app> [--appimage] [--out dir] [--native-driver path]'); process.exit(2) }
mkdirSync(outDir, { recursive: true })

const results = []
let sessionId = null
let driverProc = null

function record(name, ok, detail = '') {
  results.push({ name, ok, detail })
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? ' — ' + detail : ''}`)
}

async function wd(method, path, body) {
  const res = await fetch(base + path, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  const text = await res.text()
  let json = null
  try { json = JSON.parse(text) } catch { json = { raw: text } }
  if (!res.ok) throw new Error(`WebDriver ${method} ${path} -> ${res.status}: ${text.slice(0, 400)}`)
  return json
}

async function exec(script, args = []) {
  const r = await wd('POST', `/session/${sessionId}/execute/sync`, { script, args })
  return r.value
}

async function sleep(ms) { return new Promise((r) => setTimeout(r, ms)) }

async function waitFor(fn, timeoutMs, label) {
  const start = Date.now()
  for (;;) {
    try { const v = await fn(); if (v) return v } catch { /* retry */ }
    if (Date.now() - start > timeoutMs) throw new Error(`timeout waiting for ${label}`)
    await sleep(500)
  }
}

async function clickButtonByText(text) {
  return exec(`const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()===${JSON.stringify(text)}); if(b){b.click(); return true} return false`)
}

async function pageHeading() {
  return exec(`const h=document.querySelector('h1'); return h?h.textContent.trim():null`)
}

async function setInputValue(selector, value) {
  return exec(
    `const i=document.querySelector(${JSON.stringify(selector)}); if(!i) return false;
     const s=Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype,'value').set;
     s.call(i, ${JSON.stringify(value)}); i.dispatchEvent(new Event('input',{bubbles:true})); return true`,
  )
}

async function shot(name) {
  try {
    const r = await wd('GET', `/session/${sessionId}/screenshot`)
    writeFileSync(`${outDir}/${name}.png`, Buffer.from(r.value, 'base64'))
  } catch (e) { console.log(`screenshot ${name} failed: ${e.message}`) }
}

async function main() {
  // 1. start tauri-driver
  const driverBin = process.env.TAURI_DRIVER ?? (await which('tauri-driver'))
  if (!driverBin) { console.error('tauri-driver not found (cargo install tauri-driver)'); process.exit(2) }
  const args = ['--port', String(port)]
  if (!isWin && !isMac) {
    const native = await which('WebKitWebDriver')
    if (!native) { console.error('WebKitWebDriver not found (apt install webkitgtk-webdriver)'); process.exit(2) }
    args.push('--native-driver', native)
  }
  if (isWin) {
    const native = nativeDriverArg || process.env.MSEDGEDRIVER || process.env.TAURI_NATIVE_DRIVER || await which('msedgedriver')
    if (native) args.push('--native-driver', native)
  }
  driverProc = spawn(driverBin, args, {
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, WEBKIT_DISABLE_COMPOSITING_MODE: '1' },
  })
  driverProc.stderr.on('data', (d) => process.env.E2E_DEBUG && process.stderr.write(d))
  await waitFor(async () => {
    try { const s = await wd('GET', '/status'); return s.value?.ready === true } catch { return false }
  }, 60000, 'tauri-driver ready')
  console.log(`tauri-driver ready on :${port} (${driverBin})`)

  // 2. create session -> launches the app (retry: WebView2 DevTools port can be flaky)
  let session = null
  let lastErr = null
  for (let attempt = 1; attempt <= (isWin ? 3 : 1); attempt++) {
    try {
      session = await wd('POST', '/session', {
        capabilities: {
          alwaysMatch: {
            'tauri:options': {
              application: app,
              args: useAppImage ? ['--appimage-extract-and-run'] : [],
              env: { WEBKIT_DISABLE_COMPOSITING_MODE: '1' },
            },
          },
        },
      })
      break
    } catch (e) {
      lastErr = e
      console.log(`session attempt ${attempt} failed: ${e.message}`)
      await sleep(4000)
    }
  }
  if (!session) throw lastErr
  sessionId = session.value.sessionId
  console.log(`session ${sessionId} launched ${basename(app)}`)

  // 3. wait for frontend readiness + hook error collectors
  await waitFor(() => exec(
    `return document.readyState==='complete' && !!document.querySelector('h1')`,
  ), 30000, 'app window + frontend ready')
  await exec(`window.__errs=[]; window.addEventListener('error',e=>__errs.push(String(e.message)));
    window.addEventListener('unhandledrejection',e=>__errs.push(String(e.reason))); return true`)
  const title = await exec('return document.title')
  record('window title is SysAtlas', /sysatlas/i.test(title ?? ''), `title=${title}`)

  const NAV = ['Overview', 'Operating System', 'CPU', 'GPU', 'Memory', 'Storage',
    'Battery & Power', 'Network', 'Motherboard', 'Peripherals', 'Processes',
    'Monitoring', 'Diagnostics', 'Reports', 'Settings']

  // 4. navigate every page, assert heading
  for (const label of NAV) {
    const clicked = await clickButtonByText(label)
    if (!clicked) { record(`nav to ${label}`, false, 'nav button not found'); continue }
    // Pages lazy-load, so wait until the heading IS this page (not the previous one).
    const h = await waitFor(async () => ((await pageHeading()) === label ? label : null), 15000, `heading ${label}`)
    record(`nav to ${label}`, h === label, `h1=${h}`)
    await sleep(400)
  }
  await shot('e2e-settings-page')

  // 5. Processes: search interaction
  await clickButtonByText('Processes')
  await waitFor(() => exec(`return document.body.textContent.includes('processes')`), 15000, 'processes table')
  const before = await exec(`return (document.body.textContent.match(/Showing \\d+ of \\d+ processes/)||['?'])[0]`)
  await setInputValue('input[aria-label="Filter processes"]', 'zzz-no-such-proc')
  await sleep(600)
  const after = await exec(`return (document.body.textContent.match(/Showing \\d+ of \\d+ processes/)||['?'])[0]`)
  record('process search filters to no-match', before !== after && /Showing 0 of/.test(after), `${before} -> ${after}`)
  await setInputValue('input[aria-label="Filter processes"]', '')
  await shot('e2e-processes')

  // 6. Settings: theme switch applied to <html>
  await clickButtonByText('Settings')
  await waitFor(pageHeading, 10000, 'settings heading')
  await clickButtonByText('Dark')
  await sleep(400)
  const dark = await exec(`return document.documentElement.classList.contains('dark') && document.documentElement.style.colorScheme`)
  record('theme Dark applies .dark + color-scheme', dark === 'dark', `got=${dark}`)
  await shot('e2e-theme-dark')
  await clickButtonByText('Light')
  await sleep(300)
  const light = await exec(`return !document.documentElement.classList.contains('dark')`)
  record('theme Light removes .dark', light === true)

  // 7. Monitoring: live sample appears
  await clickButtonByText('Monitoring')
  const live = await waitFor(() => exec(`return /Live · \\d+ sample/.test(document.body.textContent) ? document.body.textContent.match(/Live · \\d+ sample\\(s\\)/)[0] : null`), 20000, 'live sample badge')
  record('monitoring polls live samples', !!live, live)
  await shot('e2e-monitoring')

  // 8. Diagnostics: run only via button, report renders
  await clickButtonByText('Diagnostics')
  await waitFor(pageHeading, 10000, 'diagnostics heading')
  const ranBefore = await exec(`return document.body.textContent.includes('Checks (')`)
  await clickButtonByText('Run checks')
  const checks = await waitFor(() => exec(`return (document.body.textContent.match(/Checks \\(\\d+\\)/)||[null])[0]`), 30000, 'diagnostics report')
  record('diagnostics run on demand and render checks', ranBefore === false && !!checks, `before=${ranBefore} -> ${checks}`)
  await shot('e2e-diagnostics')

  // 9. Reports: save a snapshot via UI, see it listed
  await clickButtonByText('Reports')
  await waitFor(pageHeading, 10000, 'reports heading')
  await setInputValue('input[aria-label="Snapshot label"]', 'e2e-snapshot')
  const saveBtn = await clickButtonByText('Save snapshot')
  await waitFor(() => exec(`return document.body.textContent.includes('e2e-snapshot')`), 15000, 'saved snapshot listed')
  record('snapshot saved from UI and listed', saveBtn === true)
  await shot('e2e-reports')

  // 10. Network: sensitivity messaging present
  await clickButtonByText('Network')
  await waitFor(() => exec(`return document.body.textContent.includes('sensitive')`), 15000, 'network page')
  const sens = await exec(`return /stay on this machine/.test(document.body.textContent)`)
  record('network page shows sensitivity notice', sens === true)

  // 11. no unhandled JS errors during the whole session
  const errs = await exec('return window.__errs')
  record('no unhandled JS errors / rejections', Array.isArray(errs) && errs.length === 0, JSON.stringify(errs ?? []).slice(0, 300))

  await shot('e2e-final')
}

try {
  await main()
} catch (e) {
  record('e2e run completed', false, e.message)
  if (sessionId) { try { await shot('e2e-failure') } catch {} }
} finally {
  if (sessionId) { try { await wd('DELETE', `/session/${sessionId}`) } catch {} }
  if (driverProc) driverProc.kill('SIGTERM')
}

const failed = results.filter((r) => !r.ok)
console.log(`\n=== E2E SUMMARY: ${results.length - failed.length}/${results.length} passed ===`)
writeFileSync(`${outDir}/results.json`, JSON.stringify({ when: new Date().toISOString(), app, results }, null, 2))
process.exit(failed.length === 0 ? 0 : 1)
