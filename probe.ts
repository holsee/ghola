import { chromium } from 'playwright'
import { createServer } from 'node:http'
import { createReadStream, statSync } from 'node:fs'
const s = createServer((req, res) => {
  const name = req.url!.slice(1)
  if (
    !/^(model.tflite|glr.tflite|node_modules\/@litertjs\/core\/(dist|wasm)\/[\w.]+)$/.test(name)
  ) {
    res.end('')
    return
  }
  res.setHeader(
    'Content-Type',
    name.endsWith('js')
      ? 'text/javascript'
      : name.endsWith('wasm')
        ? 'application/wasm'
        : 'application/octet-stream',
  )
  res.setHeader('Content-Length', statSync(name).size)
  createReadStream(name).pipe(res)
})
async function probe() {
  s.listen(18763, '127.0.0.1')
  const browser = await chromium.launch({ channel: 'msedge' })
  try {
    const page = await browser.newPage()
    page.on('console', (m) => console.log(m.text()))
    await page.goto('http://127.0.0.1:18763/')
    await page.evaluate(async () => {
      const base = '/node_modules/@litertjs/core/'
      const lib: typeof import('@litertjs/core') = await import(base + 'dist/probe.js')
      await lib.loadLiteRt(base + 'wasm/')
      for (const [file, size] of [
        ['glr', 448],
        ['model', 252],
      ] as const) {
        const model = await lib.loadAndCompile('/' + file + '.tflite', { accelerator: 'wasm' })
        const input = new lib.Tensor(new Uint8Array(size * size * 3), [1, size, size, 3])
        try {
          console.log(
            JSON.stringify(model.getInputDetails()),
            JSON.stringify(model.getOutputDetails()),
          )
          const out = await model.run(input)
          try {
            console.log(out[0].toTypedArray().slice(0, 3).join(','))
          } finally {
            out.forEach((tensor) => {
              tensor.delete()
            })
          }
        } finally {
          input.delete()
          model.delete()
        }
      }
    })
  } finally {
    await browser.close()
    s.close()
  }
}
probe().catch((e) => {
  console.error(e)
  process.exit(1)
})
