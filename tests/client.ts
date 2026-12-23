// Runs inside Edge, served exclusively by the test harness.
async function compare(a: Float32Array, response: Response) {
  const b = new Float32Array(await response.arrayBuffer())
  if (a.length !== b.length) throw Error('packet size')
  return a.reduce((d, v, j) => Math.max(d, Math.abs(v - b[j])), 0)
}
async function parity() {
  const path = '/generated/core.js'
  const { sample, neutral }: typeof import('../web/core.js') = await import(path)
  const errors = []
  for (let i = 1; i <= 4; i++) {
    errors.push(await compare(await sample(i), await fetch('/sample/' + i)))
    errors.push(await compare(await sample(i, 27), await fetch('/motion/' + i + '/27')))
    const { pair } = await (await fetch('/demo/' + i)).json()
    errors.push(
      await compare(
        await neutral(pair[1]),
        await fetch('/shape', { method: 'POST', body: new Float32Array(pair[1]) }),
      ),
    )
  }
  return Math.max(...errors)
}
async function jitter() {
  const path = '/generated/stabilize.js'
  const { stabilizeClip } = await import(path)
  const data = new Float32Array(await (await fetch('/motion.bin')).arrayBuffer())
  const size = data.length / 241,
    copy = data.slice()
  stabilizeClip(copy, size)
  const poses: number[][] = []
  for (let i = 0; i < copy.length; i += size) {
    poses.push(Array.from(copy.subarray(i, i + 9)))
    if (copy.subarray(i + 9, i + size).some((v, j) => v !== data[i + j + 9]))
      throw Error('Changed expression')
  }
  return { poses, max: await parity() }
}
function errors(data: Float32Array, gap: number, ref: Float32Array) {
  const diff = data.map((x, i) => Math.abs(x - ref[i]))
  const rms = Math.sqrt(diff.slice(27).reduce((s, x) => s + x * x, 0) / (data.length - 27))
  return [
    Math.max(...diff.slice(0, 9)),
    Math.max(...diff.slice(9, 27)),
    rms * 1000,
    Math.abs(gap - ref[data.length]),
  ]
}
const surface = document.createElement('canvas')
surface.width = 640
surface.height = 360
async function profile(i: number) {
  const path = '/generated/fast.js'
  const { fast }: typeof import('../web/fast.js') = await import(path)
  const blob = await (await fetch('/frame/' + i + '.jpg')).blob()
  const ref = new Float32Array(await (await fetch('/frame/' + i + '.bin')).arrayBuffer())
  const stages: number[] = []
  const t = performance.now()
  const packet = await fast(blob, [], undefined, stages)
  const end = performance.now()
  const bitmap = await createImageBitmap(blob)
  if (surface.width !== bitmap.width) surface.width = bitmap.width
  if (surface.height !== bitmap.height) surface.height = bitmap.height
  const start = performance.now()
  surface.getContext('2d')!.drawImage(bitmap, 0, 0)
  const direct = await fast(surface, [], undefined, stages)
  const done = performance.now()
  bitmap.close()
  const response = await fetch('/track', { method: 'POST', body: blob })
  const native = new Float32Array(await response.arrayBuffer())
  const latency = performance.now() - done
  return {
    time: [
      end - t,
      stages[0] - t,
      stages[1] - stages[0],
      end - stages[1],
      done - start,
      stages[3] - stages[2],
      latency,
      Number(response.headers.get('X-Compute-Ms')),
    ],
    jpeg: errors(packet, packet.gap!, ref),
    direct: errors(direct, direct.gap!, ref),
    native: errors(native, Number(response.headers.get('X-Aperture')), ref),
  }
}
Object.assign(window, { jitter, profile })
