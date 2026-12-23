import { transformFileSync } from '@babel/core'
import { chromium } from 'playwright'
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'

async function cover() {
  mkdirSync('target/instrumented', { recursive: true })
  for (const name of readdirSync('web')) {
    const script = transformFileSync('web/' + name, {
      presets: ['@babel/preset-typescript'],
      plugins: [
        [
          'istanbul',
          { extension: ['.ts'], coverageGlobalScopeFunc: false, coverageGlobalScope: 'globalThis' },
        ],
      ],
    })
    writeFileSync('target/instrumented/' + name.replace('.ts', '.js'), script!.code!)
  }
  const browser = await chromium.launch({ channel: 'msedge', args: ['--disable-webgl'] })
  try {
    const page = await browser.newPage({ permissions: [], viewport: { width: 1440, height: 900 } })
    const errors: Error[] = []
    page.on('pageerror', (e) => errors.push(e))
    page.setDefaultTimeout(30000)
    await page.addInitScript(() => {
      navigator.mediaDevices.getUserMedia = async () => {
        const canvas = document.createElement('canvas')
        const img = new Image()
        img.src = '/fixture/0.jpg'
        await img.decode()
        canvas.width = 384
        canvas.height = 480
        const stream = canvas.captureStream(20)
        const timer = setInterval(() => {
          if (!stream.active) clearInterval(timer)
          canvas.getContext('2d')!.drawImage(img, 0, 0)
        }, 50)
        return stream
      }
    })
    await page.route('**/generated/*.js', (route) => {
      const name = new URL(route.request().url()).pathname.split('/').pop()!
      if (name.startsWith('vision_')) return route.continue()
      return route.fulfill({ contentType: 'text/javascript', path: 'target/instrumented/' + name })
    })
    await page.route('**/fixture/0.jpg', (route) => route.fulfill({ path: 'fixtures/0.jpg' }))
    await page.goto('http://127.0.0.1:' + (process.env.GHOLA_PORT || '18658'))
    await page.click('#samples button:nth-child(2)')
    await page.click('#transparent')
    await page.click('#transparent')
    await page.click('#wire')
    await page.click('#wire')
    await page.click('#play')
    await page.waitForTimeout(800)
    await page.click('#play')
    await page.click('#pilot')
    await page.click('#toggle:enabled')
    await page.click('#exit')
    await page.click('#precision')
    await page.click('#demo')
    await page.click('#save')
    await page.click('#keep')
    await page.setInputFiles('#file', 'public/image_02.jpg')
    await page.waitForFunction(() => document.querySelector('#mode')?.textContent === 'My photo')
    await page.click('#camera')
    await page.waitForFunction(() =>
      document.querySelector('#status')!.textContent!.includes('Live'),
    )
    const regression = page.waitForResponse('**/regress')
    await page.selectOption('#quality', '/regress')
    if (!(await regression).ok()) throw Error('GMR tracking failed')
    await page.selectOption('#quality', '/track')
    await page.locator('#amount').press('ArrowLeft')
    await page.click('#fit')
    await page.waitForFunction(() => document.querySelector('#mode')?.textContent === 'Camera fit')
    await page.click('#camera')
    // Isolate the optional-expression protocol from optimizer timing.
    await page.routeWebSocket('**/guide', (socket) => {
      socket.onMessage((message) => {
        const step = message === 'skip' ? 8 : 7
        socket.send(JSON.stringify({ step }))
      })
    })
    await page.click('#precision')
    await page.click('#begin')
    await page.click('#skip')
    await page.waitForFunction(() => document.querySelector('progress')?.value === 8)
    await page.click('#cancel')
    await page.evaluate(async () => {
      const path = '/generated/mesh.js'
      const { createViewer } = await import(path)
      const viewer = await createViewer(document.querySelector('#viewer'))
      const data = new Float32Array(await (await fetch('/neutral.bin')).arrayBuffer())
      viewer.set(data)
      const frame = Object.assign(data.slice(53475), { gap: 0 })
      viewer.pose(frame)
      await new Promise(requestAnimationFrame)
    })
    await page.evaluate(() => window.dispatchEvent(new Event('pagehide')))
    const coverage = await page.evaluate(() => Reflect.get(window, '__coverage__'))
    if (errors.length) throw errors[0]
    writeFileSync('target/browser.json', JSON.stringify(coverage))
  } finally {
    await browser.close()
  }
}
cover().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
