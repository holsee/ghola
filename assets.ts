import { readFileSync, writeFileSync, copyFileSync, mkdirSync } from 'node:fs'
import { unzipSync } from 'fflate'
const dir = 'public/generated/'
mkdirSync(dir, { recursive: true })
copyFileSync('target/wasm32-unknown-unknown/release/ghola.wasm', dir + 'ghola.wasm')
const vision = 'node_modules/@mediapipe/tasks-vision/'
for (const file of [
  'LICENSE',
  'NOTICE',
  'vision_bundle.mjs',
  'wasm/vision_wasm_internal.js',
  'wasm/vision_wasm_internal.wasm',
  'wasm/vision_wasm_module_internal.js',
  'wasm/vision_wasm_module_internal.wasm',
]) {
  copyFileSync(vision + file, dir + file.split('/').pop())
}
copyFileSync('face.task', dir + 'face.task')
function archive(path: string) {
  const files = unzipSync(readFileSync(path + '.npz'))
  return (name: string) => {
    const b = files[name + '.npy']
    const start = 10 + b[8] + 256 * b[9]
    const header = new TextDecoder().decode(b.subarray(10, start))
    if (name === 'b' && header.includes("'<f8'")) {
      return Buffer.from(Float32Array.from(new Float64Array(b.slice(start).buffer)).buffer)
    }
    if (
      !(header.includes("'<f4'") || header.includes("'<i4'")) ||
      !header.includes("'fortran_order': False")
    )
      throw Error(path + ' ' + name)
    return Buffer.from(b.buffer, b.byteOffset + start, b.length - start)
  }
}
const head = archive('head')
mkdirSync('target/model', { recursive: true })
for (const name of ['quads', 'vertex_groups', 'mirror_indices', 'skinning_weights'])
  writeFileSync('target/model/' + name, head(name))
const metrics = JSON.parse(readFileSync('results.json', 'utf8'))
for (let i = 1; i <= 4; i++) {
  const values = archive('precision' + i)
  const pair = ['instant', 'precision'].map((k) =>
    Array.from(new Float32Array(Uint8Array.from(values(k)).buffer)),
  )
  writeFileSync(
    dir + 'demo' + i + '.json',
    JSON.stringify({ pair, metrics: metrics[i - 1], ranges: [] }),
  )
}
writeFileSync(
  dir + 'basis.bin',
  Buffer.concat(
    [
      'template_vertex_positions',
      'template_joint_positions',
      'vertex_identity_basis',
      'joint_identity_basis',
      'expression_basis',
    ].map(head),
  ),
)
for (let i = 1; i <= 4; i++) {
  const image = archive('image_0' + i),
    clip = archive('clip' + i)
  writeFileSync(dir + 'training' + i + '.bin', Buffer.concat(['b', 'expr'].map(clip)))
  writeFileSync(dir + 'image' + i + '.bin', Buffer.concat(['identity', 'expr', 'rot'].map(image)))
  writeFileSync(dir + 'clip' + i + '.bin', Buffer.concat(['expr', 'pose', 'rot'].map(clip)))
}
