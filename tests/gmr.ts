// Fails when live GMR leaves the GPU or slows down. Options:
//   --profile          all 241 frames written by tests.benchmark
//   --save <file>      keep the packets
//   --compare <file>   report the largest differences from kept packets
import assert from 'node:assert/strict'
import { appendFileSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
const base = 'http://127.0.0.1:' + (process.env.GHOLA_PORT || '18658')
const LIMIT = 150
function option(name: string) {
  const i = process.argv.indexOf('--' + name)
  return i < 0 ? '' : process.argv[i + 1]
}
const quantile = (v: number[], q: number) =>
  [...v].sort((a, b) => a - b)[Math.floor(q * (v.length - 1))]
function inputs() {
  if (process.argv.includes('--profile'))
    return [...Array(241).keys()].map((i) => 'target/frames/' + i + '.jpg')
  return readdirSync('fixtures').map((name) => 'fixtures/' + name)
}
async function frame(path: string) {
  const body = readFileSync(path)
  const start = performance.now()
  const r = await fetch(base + '/regress', { method: 'POST', headers: { Origin: base }, body })
  const packet = new Float32Array(await r.arrayBuffer())
  const total = performance.now() - start
  assert(r.ok, path)
  assert(packet.length === 53490 && packet.every(Number.isFinite))
  const stages = r.headers
    .get('Server-Timing')!
    .split(', ')
    .map((part) => part.split(';dur='))
    .map(([name, ms]) => [name, Number(ms)] as const)
  const native = stages.reduce((sum, [, ms]) => sum + ms, 0)
  return { packet, stages: [...stages, ['transport', total - native], ['total', total]] as const }
}
function save(packets: Float32Array[], file: string) {
  writeFileSync(file, '')
  for (const packet of packets) appendFileSync(file, new Uint8Array(packet.buffer))
}
function compare(packets: Float32Array[], file: string) {
  const reference = new Float32Array(Uint8Array.from(readFileSync(file)).buffer)
  const error = [0, 0]
  packets.forEach((packet, i) =>
    packet.forEach((v, j) => {
      const k = Number(j >= 27)
      error[k] = Math.max(error[k], Math.abs(v - reference[i * packet.length + j]))
    }),
  )
  console.log('largest difference, rotation entries and expression metres', error)
  assert(error[0] < 0.001 && error[1] < 0.00002)
}
async function run() {
  const rows = []
  for (const path of inputs()) rows.push(await frame(path))
  const warm = rows.slice(1)
  rows[0].stages.forEach(([name, first], i) => {
    const times = warm.map((row) => row.stages[i][1])
    const summary = [first, quantile(times, 0.5), quantile(times, 0.95)]
    console.log(name.padEnd(10), 'first/p50/p95 ms', ...summary.map((v) => v.toFixed(1)))
  })
  const packets = rows.map((row) => row.packet)
  if (option('save')) save(packets, option('save'))
  if (option('compare')) compare(packets, option('compare'))
  const accelerated = warm.every((row) => row.stages.some(([name]) => name === 'gmr-gpu'))
  const median = quantile(
    warm.map((row) => row.stages.at(-1)![1]),
    0.5,
  )
  if (process.env.GHOLA_GMR === 'cpu')
    return console.log('SKIPPED the graphics card and speed checks, because GHOLA_GMR=cpu')
  assert(accelerated, 'GMR ran on the CPU. See the reason in the studio output')
  assert(median < LIMIT, 'median GMR frame took ' + median + ' ms')
}
await run()
