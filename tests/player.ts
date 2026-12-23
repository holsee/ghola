import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { chromium, type Page } from 'playwright'
import { PNG } from 'pngjs'
import { transformFileSync } from '@babel/core'
const url = 'http://127.0.0.1:' + (process.env.GHOLA_PORT || 18658)
function rotation(frames: number[][]) {
  return frames.slice(1).map((a, i) => {
    const d = a.reduce((s, x, j) => s + (x - frames[i][j]) ** 2, 0)
    return (360 / Math.PI) * Math.asin(Math.sqrt(d / 8))
  })
}
function quantile(values: number[], q = 0.5) {
  return [...values].sort((a, b) => a - b)[Math.floor(q * values.length)]
}
async function check(p: Page) {
  const { poses, max }: { poses: number[][]; max: number } = await p.evaluate(() =>
    Reflect.get(window, 'jitter')(),
  )
  assert(max < 1e-5)
  const raw = new Float32Array(Uint8Array.from(readFileSync('public/motion.bin')).buffer)
  const a = rotation(poses.map((_, i) => Array.from(raw.slice(i * 53491, i * 53491 + 9))))
  const b = rotation(poses)
  console.log(
    'parity max',
    max,
    'still/turn medians before/after',
    ...[a, b].map((x) => [quantile(x.slice(0, 40)), quantile(x.slice(44, 80))]),
  )
  assert(quantile(b.slice(0, 40)) < quantile(a.slice(0, 40)))
  assert(quantile(b.slice(44, 80)) > 0.85 * quantile(a.slice(44, 80)))
}
async function pilot(p: Page, software: boolean) {
  await p.click('#samples button:nth-child(2)')
  await p.locator('#mode').filter({ hasText: 'Sample 02' }).waitFor()
  await p.click('#pilot')
  await p.waitForSelector('#toggle:enabled')
  await p.locator('#film').evaluate(
    (v: HTMLVideoElement) =>
      new Promise<void>((resolve) => {
        function played() {
          if (v.currentTime > 0.2) resolve()
        }
        played()
        v.addEventListener('timeupdate', played)
      }),
  )
  await p.click('#toggle')
  const film = p.locator('#film')
  assert(await film.evaluate((v: HTMLVideoElement) => v.paused))
  const canvas = p.locator('#mesh canvas')
  assert.equal((await canvas.getAttribute('data-renderer')) === 'software', software)
  async function pixels() {
    const image = PNG.sync.read(await canvas.screenshot())
    let blue = 0
    for (let i = 0; i < image.data.length; i += 4)
      if (image.data[i + 2] - image.data[i] > 55) blue++
    assert(blue / (image.width * image.height) > 0.07)
    return image.data
  }
  const distance = (a: Buffer, b: Buffer) =>
    a.reduce((s, x, i) => s + Math.abs(x - b[i]), 0) / (a.length * 0.75)
  const start = await pixels()
  await p.locator('#seek').evaluate((s: HTMLInputElement) => {
    s.value = '81'
    s.dispatchEvent(new Event('input'))
  })
  await p.waitForTimeout(500)
  assert(Math.abs((await film.evaluate((v: HTMLVideoElement) => v.currentTime)) - 81 / 24) < 0.05)
  const turn = await pixels()
  assert(distance(turn, start) > 2)
  await p.click('#pilotDialog #wire')
  assert(distance(await pixels(), turn) > 1)
  await p.click('#restart')
  await p.waitForTimeout(550)
  const time = await film.evaluate((v: HTMLVideoElement) => (v.paused ? -1 : v.currentTime))
  assert(time > 0 && time < 3)
  await p.click('#exit')
  assert.equal(await p.innerText('#mode'), 'Sample 02')
  console.log('pilot passed', software ? 'software' : 'WebGL')
}
type Row = { time: number[]; jpeg: number[]; native: number[]; direct: number[] }
async function profile(p: Page, count: number) {
  const rows: Row[] = []
  for (let i = 0; i < count; i++)
    rows.push(await p.evaluate((i) => Reflect.get(window, 'profile')(i), i))
  console.log('cold', rows[0].time)
  for (const q of [0.5, 0.95])
    console.log(
      'timing',
      q,
      rows[0].time.map((_, i) =>
        quantile(
          rows.map((r) => r.time[i]),
          q,
        ),
      ),
    )
  for (const k of ['jpeg', 'native', 'direct'] as const) {
    const max = rows[0][k].map((_, i) => Math.max(...rows.map((row) => row[k][i])))
    console.log(k, max)
    assert(max.every((x, i) => x < [0.002, 0.005, 0.02, 0.001][i]))
  }
}
async function run(software: boolean) {
  const browser = await chromium.launch({
    channel: 'msedge',
    args: [
      software ? '--disable-webgl' : '--enable-unsafe-swiftshader',
      '--use-fake-device-for-media-stream',
    ],
  })
  try {
    const p = await browser.newPage({ permissions: [], viewport: { width: 1440, height: 900 } })
    const errors: Error[] = []
    p.on('pageerror', (e) => errors.push(e))
    await p.addInitScript(() => {
      navigator.mediaDevices.getUserMedia = () => {
        throw Error('blocked')
      }
    })
    await p.route('**/frame/*', (r) =>
      r.fulfill({
        path:
          (process.env.GHOLA_COVERAGE ? 'target/smoke/' : 'target/frames/') +
          r.request().url().split('/').pop(),
      }),
    )
    const script = transformFileSync('tests/client.ts', {
      presets: ['@babel/preset-typescript'],
      plugins: process.env.GHOLA_COVERAGE
        ? [
            [
              'istanbul',
              {
                exclude: [],
                extension: ['.ts'],
                coverageGlobalScopeFunc: false,
                coverageGlobalScope: 'globalThis',
              },
            ],
          ]
        : [],
    })
    await p.addInitScript({ content: script!.code! })
    const open = new Set<string>()
    p.on('request', (r) => open.add(r.url()))
    p.on('requestfinished', (r) => open.delete(r.url()))
    await p.goto(url).catch((cause) => {
      throw Error('Page did not load. Unfinished: ' + [...open].join(' '), { cause })
    })
    await p.waitForSelector('#samples button:enabled')
    if (process.argv.includes('--profile')) return await profile(p, 241)
    await pilot(p, software)
    if (!software) {
      await check(p)
      if (process.env.GHOLA_COVERAGE) {
        await profile(p, 1)
        writeFileSync(
          'target/client.json',
          JSON.stringify(await p.evaluate(() => Reflect.get(window, '__coverage__'))),
        )
      }
    }
    assert.deepEqual(errors, [])
  } finally {
    await browser.close()
  }
}
await run(false)
if (!process.argv.includes('--profile')) await run(true)
