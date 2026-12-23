import { readFileSync, writeFileSync } from 'node:fs'
const dir = 'public/generated/'
const values = (file: string) => new Float32Array(Uint8Array.from(readFileSync(file)).buffer)
async function run() {
  const { instance } = await WebAssembly.instantiate(readFileSync(dir + 'ghola.wasm'))
  const core = instance.exports as unknown as {
    memory: WebAssembly.Memory
    buffer(): number
    compute(full: number): void
  }
  const start = core.buffer(),
    basis = values(dir + 'basis.bin'),
    frames = values('target/inputs.bin')
  const heap = new Float32Array(core.memory.buffer, start)
  heap.set(basis)
  const size = 53490,
    output = new Float32Array(size * 241)
  const times = []
  for (let i = 0; i < 241; i++) {
    const t = performance.now()
    heap.set(frames.subarray(i * 419, (i + 1) * 419), basis.length + 253)
    core.compute(0)
    output.set(heap.subarray(basis.length + 672 + 53475, basis.length + 672 + 53475 + size), i * size)
    times.push(performance.now() - t)
  }
  writeFileSync('target/outputs.bin', output)
  console.log('WASM motion ms p50/p95', times.sort((a, b) => a - b)[120], times[228])
}
run()
