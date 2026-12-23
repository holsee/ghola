import { chromium, type Page } from 'playwright'
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { basename } from 'node:path'
const base = 'http://127.0.0.1:' + (process.env.GHOLA_PORT || '18658')
type Mode = number | 'deny' | 'blank' | 'follow'
declare global {
  interface Window {
    fixture: Mode
    calls: number
    mock: MediaStream
  }
}
function fixture() {
  window.fixture = 'deny'
  window.calls = 0
  navigator.mediaDevices.getUserMedia = async () => {
    window.calls++
    if (window.fixture === 'deny') throw Error('denied')
    const canvas = document.createElement('canvas')
    canvas.width = 384
    canvas.height = 480
    const ctx = canvas.getContext('2d')!
    const pics = await Promise.all(
      [...Array(12).keys(), '13_0', '0_-34'].map(async (i) => {
        const img = new Image()
        img.src = '/fixture/' + i + '.jpg'
        await img.decode()
        return img
      }),
    )
    const stream = (window.mock = canvas.captureStream(20))
    const timer = setInterval(() => {
      if (!stream.active) clearInterval(timer)
      ctx.fillRect(0, 0, 384, 480)
      if (window.fixture === 'blank') return
      const index =
        typeof window.fixture === 'number'
          ? window.fixture
          : Math.min(11, document.querySelector('progress')!.value)
      ctx.drawImage(pics[index], 0, 0)
    }, 45)
    return stream
  }
}
async function collect(p: Page, name: string) {
  const data = await p.evaluate(() => Reflect.get(window, '__coverage__'))
  if (data) writeFileSync('target/' + name + '.json', JSON.stringify(data))
}
async function exercise(test: (p: Page) => Promise<void>, software = false) {
  const browser = await chromium.launch({
    channel: 'msedge',
    args: [
      software ? '--disable-webgl' : '--enable-unsafe-swiftshader',
      '--use-fake-device-for-media-stream',
    ],
  })
  try {
    const p = await browser.newPage({ viewport: { width: 1460, height: 904 } })
    const errors: Error[] = []
    p.on('pageerror', (e) => errors.push(e))
    p.setDefaultTimeout(35000)
    await p.route('**/fixture/*', (r) =>
      r.fulfill({ path: 'fixtures/' + basename(r.request().url()) }),
    )
    await p.addInitScript(fixture)
    if (process.env.GHOLA_COVERAGE)
      await p.route('**/generated/*.js', (r) => {
        const name = basename(r.request().url())
        return name.startsWith('vision_')
          ? r.continue()
          : r.fulfill({
              contentType: 'text/javascript',
              path: 'target/instrumented/' + name,
            })
      })
    await p.goto(base)
    try {
      await test(p)
    } catch (error) {
      console.error((await p.locator('body').innerText()).slice(-600))
      throw error
    }
    assert.deepEqual(errors, [])
    console.log('PASS', test.name, software ? 'software' : 'WebGL')
  } finally {
    await browser.close()
  }
}
const mode = (p: Page, value: Mode) =>
  p.evaluate((v) => {
    window.fixture = v
  }, value)
async function click(p: Page, ...ids: string[]) {
  for (const id of ids) await p.click('#' + id)
}
async function stopped(p: Page) {
  assert.equal(await p.evaluate(() => window.mock.active), false)
}
async function empty(p: Page) {
  assert.equal(await p.evaluate(() => localStorage.length), 0)
}
async function progress(p: Page, first: number, end = first) {
  for (let i = first; i <= end; i++)
    await p.waitForFunction((k) => document.querySelector('progress')?.value === k, i)
}
async function hint(p: Page, value: Mode, text: string) {
  await mode(p, value)
  await p.locator('#feedback').filter({ hasText: text }).waitFor()
}
async function precision(p: Page) {
  await click(p, 'precision')
  assert.equal(await p.evaluate(() => window.calls), 0)
  await click(p, 'demo', 'onlyA', 'onlyB', 'both', 'save', 'keep', 'reopen', 'revert')
  assert.equal(await p.innerText('#mode'), 'Instant')
  await collect(p, 'test_precision_first')
  await p.reload()
  await click(p, 'precision', 'restore', 'forget', 'discard')
  await empty(p)
  await click(p, 'precision', 'begin', 'retry')
  await mode(p, 'blank')
  await click(p, 'begin')
  await hint(p, 'blank', 'Center one face')
  await click(p, 'cancel')
  await stopped(p)
  await mode(p, 0)
  await click(p, 'precision', 'begin')
  await progress(p, 1)
  await hint(p, 0, 'Turn to your left')
  await hint(p, 12, 'little further to your left')
  await p.setViewportSize({ width: 375, height: 667 })
  await p.waitForTimeout(300)
  assert(await p.locator('dialog[open]').evaluate((el) => el.scrollHeight <= el.clientHeight))
  await p.setViewportSize({ width: 1460, height: 904 })
  for (const m of [0, 'blank'] as const) {
    await hint(p, 1, 'Hold still')
    await hint(p, m, m === 0 ? 'Turn to your left' : 'Center one face')
    assert.equal(await p.getAttribute('#hold', 'aria-valuenow'), '0')
  }
  assert(!(await p.isVisible('#turn b')))
  await p.locator('#feedback').evaluate((el) => {
    new MutationObserver(() => {
      if (el.textContent!.includes('Captured')) el.setAttribute('data-captured', 'true')
    }).observe(el, { childList: true, subtree: true, characterData: true })
  })
  await hint(p, 1, 'Hold still')
  await p.waitForSelector('#feedback[data-captured]')
  await hint(p, 0, 'Turn to your right')
  await hint(p, 2, 'Hold still')
  await progress(p, 3)
  await hint(p, 0, 'Lift your chin')
  await hint(p, 13, 'Lower your chin')
  await hint(p, 3, 'Hold still')
  await progress(p, 4)
  await hint(p, 0, 'Lower your chin')
  await hint(p, 4, 'Hold still')
  await mode(p, 'follow')
  await progress(p, 5, 11)
  await p.waitForSelector('#review', { timeout: 120000 })
  await stopped(p)
  console.log(await p.innerText('#review'))
  await click(p, 'keep', 'camera')
  await p.locator('#status').filter({ hasText: 'Live' }).waitFor()
  assert.equal(await p.innerText('#mode'), 'Precision')
  await click(p, 'camera')
  await stopped(p)
  await collect(p, 'test_precision')
}
async function start(p: Page, cancel = false) {
  await mode(p, 0)
  await click(p, 'camera', 'overlay')
  await p.waitForSelector('#freeze:enabled')
  if (cancel) {
    await click(p, 'freeze')
    assert.equal(await p.innerText('#freeze'), 'Resume')
    await mode(p, 'blank')
    await click(p, 'freeze')
    await p.locator('#status').filter({ hasText: 'Looking for one face' }).waitFor()
    await mode(p, 0)
    await p.waitForSelector('#freeze:enabled')
  }
  await click(p, 'auto')
  await stopped(p)
  await mode(p, cancel ? 'blank' : 'follow')
  await click(p, 'autoBegin')
  if (cancel) {
    await hint(p, 'blank', 'Center one face')
    await click(p, 'cancel')
  } else {
    await progress(p, 1, 7)
    await p.waitForSelector('#inspectFit')
    console.log(await p.innerText('#inspectFit'))
  }
  await stopped(p)
}
async function auto(p: Page) {
  const sample = await (await fetch(base + '/demo/3')).json()
  const original = sample.pair[1][4]
  sample.pair[1][4] -= 2
  await p.route('**/demo/3', (r) => r.fulfill({ json: sample }))
  async function demo() {
    await click(p, 'samples button:nth-child(3)')
    await p.locator('#mode').filter({ hasText: 'Sample 03' }).waitFor()
    await click(p, 'precision', 'demo', 'keep')
  }
  await demo()
  await start(p, true)
  await start(p)
  await p.selectOption('#checkAngle', { index: 1 })
  await click(p, 'inspectFit tbody button >> nth=0')
  await p.setViewportSize({ width: 390, height: 820 })
  assert(await p.locator('#inspectFit').evaluate((el) => el.scrollWidth <= el.clientWidth))
  await p.setViewportSize({ width: 1460, height: 904 })
  await empty(p)
  await click(p, 'inspectFit tbody button >> nth=1', 'acceptFit')
  await empty(p)
  await click(p, 'saveFit')
  const saved = await p.evaluate(() => JSON.parse(localStorage.getItem('ghola.refined.1')!))
  assert(Object.keys(saved).every((k) => ['mesh', 'lens', 'ranges', 'baseline'].includes(k)))
  await click(p, 'undoFit')
  assert.equal(await p.innerText('#mode'), 'Precision')
  await collect(p, 'test_auto_ui_first')
  await p.reload()
  await mode(p, 0)
  await click(p, 'loadFit', 'camera')
  const response = p.waitForResponse('**/overlay')
  await click(p, 'overlay')
  const r = await response
  assert(r.ok())
  assert.equal(Number(r.request().headers()['x-lens']), saved.lens)
  await click(p, 'camera')
  p.on('dialog', (d) => d.accept())
  await click(p, 'deleteFit')
  await empty(p)
  sample.pair[1][4] = original
  await demo()
  await start(p)
  assert(!(await p.isVisible('#acceptFit')))
  await click(p, 'discardFit')
  assert.equal(await p.innerText('#mode'), 'Precision')
  await empty(p)
  await collect(p, 'test_auto_ui')
}
async function request(path: string, body?: Uint8Array<ArrayBuffer>) {
  const r = await fetch(base + path, {
    method: body ? 'POST' : 'GET',
    headers: { Origin: base, 'Content-Type': 'image/jpeg' },
    body,
  })
  assert(r.ok, path)
  const data = new Float32Array(await r.arrayBuffer())
  assert(data.every(Number.isFinite))
  return data
}
async function fit() {
  const n = 53463
  const fits: Float32Array[] = []
  for (let i = 1; i <= 4; i++) {
    const body = Uint8Array.from(readFileSync('public/image_0' + i + '.jpg'))
    const data = await request('/fit', body)
    fits.push(data)
    assert.equal(data.length, n * 2 + 39)
    const ref = await request('/sample/' + i)
    const diff = data.map((v, j) => Math.abs(v - ref[j]))
    assert(diff.every((v, j) => v < (j >= n + 12 && j < n + 39 ? 0.0004 : 0.00002)))
    console.log(
      'fit',
      i,
      'max absolute errors vertices, neutral pose, pose, delta',
      ...[
        diff.slice(0, n),
        diff.slice(n, n + 12),
        diff.slice(n + 12, n + 39),
        diff.slice(n + 39),
      ].map((a) => Math.max(...a)),
    )
    assert.equal((await request('/track', body)).length, n + 27)
    const reg = await request('/regress', body)
    assert(reg.every((v, j) => Math.abs(v - data[n + 12 + j]) < 1e-4))
    const a = await request('/motion/' + i + '/10')
    const b = await request('/motion/' + i + '/55')
    assert.equal(a.length, n + 27)
    assert.notDeepEqual(a.slice(27), b.slice(27))
  }
  assert(
    Math.sqrt(fits[0].slice(0, n).reduce((v, x, i) => v + (x - fits[1][i]) ** 2, 0) / 17821) >
      0.001,
  )
  for (const origin of [base, 'http://example.org']) {
    const r = await fetch(base + '/fit', {
      method: 'POST',
      headers: { Origin: origin },
      body: 'invalid',
    })
    assert.equal(r.status, origin === base ? 422 : 403)
  }
}
await fit()
await exercise(precision)
await exercise(auto)
