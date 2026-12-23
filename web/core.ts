const vertices = 17821 * 3,
  rest = vertices + 12,
  model = rest * 254 + vertices * 383
type Core = {
  memory: WebAssembly.Memory
  buffer(): number
  compute(full: number): void
  observe(): void
  train(): void
  track(): void
}
async function binary(name: string) {
  const response = await fetch('/generated/' + name)
  if (!response.ok) throw Error('Missing ' + name)
  return response.arrayBuffer()
}
async function start() {
  const { instance } = await WebAssembly.instantiate(await binary('ghola.wasm'))
  const api = instance.exports as unknown as Core
  const offset = api.buffer()
  const basis = new Float32Array(await binary('basis.bin'))
  if (basis.length !== model) throw Error('Incompatible GNM basis')
  const arena = new Float32Array(api.memory.buffer, offset, model + 672 + rest + 27 + vertices)
  arena.set(basis)
  const input = arena.subarray(model, model + 672)
  let trained: Promise<void> | undefined
  async function fit() {
    const data = await Promise.all([1, 2, 3, 4].map((i) => binary('training' + i + '.bin')))
    for (const bytes of data) {
      const values = new Float32Array(bytes),
        n = values.length / 435
      if (!Number.isInteger(n) || !n) throw Error('Invalid training set')
      for (let i = 0; i < n; i++) {
        input.set(values.subarray(i * 52, i * 52 + 52))
        const offset = n * 52 + i * 383
        input.set(values.subarray(offset, offset + 383), 52)
        api.observe()
      }
    }
    api.train()
  }
  async function predict(values: number[], pose: number[]) {
    if (values.length !== 52 || pose.length !== 9) throw Error('Incompatible detector')
    await (trained ??= fit())
    input.set(values)
    input.set(pose, 645)
    api.track()
    return arena.slice(model + 672 + rest)
  }
  return {
    predict,
    run: (coefficients: Float32Array, frame?: number) => {
      if (frame === undefined) {
        if (coefficients.length !== 672) throw Error('Invalid identity')
        input.set(coefficients)
      } else {
        const count = coefficients.length / 428
        if (!Number.isInteger(count) || !count) throw Error('Invalid clip')
        const index = frame % count
        const expr = index * 383,
          pose = count * 383 + index * 9,
          eyes = count * 392 + index * 36 + 18
        input.set(coefficients.subarray(expr, expr + 383), 253)
        input.set(coefficients.subarray(pose, pose + 9), 645)
        input.set(coefficients.subarray(eyes, eyes + 18), 654)
      }
      api.compute(Number(frame === undefined))
      return arena.slice(model + 672 + (frame === undefined ? 0 : rest))
    },
  }
}
let ready: ReturnType<typeof start> | undefined
const cache = new Map<string, Promise<ArrayBuffer>>()
export async function sample(id: number, frame?: number) {
  const name = (frame === undefined ? 'image' : 'clip') + id + '.bin'
  const asset = cache.get(name) ?? binary(name)
  cache.set(name, asset)
  const [{ run }, bytes] = await Promise.all([(ready ??= start()), asset])
  return run(new Float32Array(bytes), frame)
}

export async function motion(values: number[], pose: number[]) {
  return (await (ready ??= start())).predict(values, pose)
}

export async function neutral(identity: number[]) {
  if (identity.length !== 253 || identity.some((x) => !Number.isFinite(x) || Math.abs(x) > 40))
    throw Error('Invalid profile')
  const input = new Float32Array(672)
  input.set(identity)
  // The camera convention flips Y and Z. Undo that flip for a canonical head.
  input.set([1, 0, 0, 0, -1, 0, 0, 0, -1], 636)
  for (const offset of [645, 654, 663]) input.set([1, 0, 0, 0, 1, 0, 0, 0, 1], offset)
  return (await (ready ??= start())).run(input)
}
