import {
  mkdirSync,
  existsSync,
  readFileSync,
  writeFileSync,
  renameSync,
  copyFileSync,
  createReadStream,
} from 'node:fs'
import { execFileSync } from 'node:child_process'
import { join, basename } from 'node:path'
import { createHash } from 'node:crypto'
import { unzipSync } from 'fflate'
const hf = 'https://huggingface.co/google/'
const glr =
  hf + 'glr-v4/resolve/e7139c988ea7c1c6f0fc481fc0a5d7198f0f217a/v4_0/tflite/glr_head_small/'
const models = [
  [
    'model.tflite',
    hf +
      'gmr-v4/resolve/d035e2875e132e7b82924862c5e05974b041364c/v4_0/tflite/gmr_head/model.tflite',
    '6ad55f8ce0404940b7ac1da758ec7a663f7b433de20f6d3146c41506ddf7e877',
  ],
  [
    'head.npz',
    hf + 'gnm-v4/resolve/8d61589a34a9d2edbaf29a36bf280421f3aab632/v4_0/gnm_head.npz',
    '89bfb586614cf9baf7afbbe552877d6e96ea9d1877117fb8d01ebca0b0a2fc44',
  ],
  [
    'face.task',
    'https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task',
    '64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff',
  ],
  [
    'glr.tflite',
    glr + 'model.tflite',
    '3bc19356b095dd4973e9781c771eb0838787f7dc5c3e1544b56c7670d01cb174',
  ],
  [
    'glr.json',
    glr + 'metadata.json',
    '6e3426d4e9d84eeef0fc6fd29b00ed01ce7ea57d7da85e729a00c16bf41102b2',
  ],
]
const jpeg =
  'https://github.com/JuliaBinaryWrappers/JpegTurbo_jll.jl/releases/download/JpegTurbo-v3.2.2/JpegTurbo.v3.2.2.x86_64-'
const pypi = 'https://files.pythonhosted.org/packages/'
const windows = [
  [
    'target/runtime/jpeg.tgz',
    jpeg + 'w64-mingw32.tar.gz',
    '8a3a9d190cbc420b118bb1d86da15624514c8a7415711e9368702af313033d5e',
  ],
  [
    'target/runtime/mp.zip',
    pypi +
      'b3/e6/6dfe1e42762837831be891206f7a860acb5f6df56c0b911c03d58b6adcbf/mediapipe-1.5.0-py3-none-win_amd64.whl',
    '7e259ee37ddbdfa3acf9f76f45d30ba366c78ac22c31093a0eeaaf05113eada7',
  ],
  [
    'target/runtime/lite.zip',
    pypi +
      '43/dc/9e87cd7f47d17db3144d1325057934b557395e82862c0c5400e6513f28f4/ai_edge_litert-2.5.0-cp312-cp312-win_amd64.whl',
    'e60b8fbce0cd9b9fa2751500951d14ea0a3f845a4fec8ccaf250ffbc2b66c68c',
  ],
]
const linux = [
  [
    'target/runtime/jpeg.tgz',
    jpeg + 'linux-gnu.tar.gz',
    'ea8b135bd5319c2e8456af94fee2639c1734e115bef247060f8024fd439f1f39',
  ],
  [
    'target/runtime/mp.zip',
    pypi +
      '6a/43/228438b0d3758fa2796fc0cdc3e01a6c5a193646c9b0f2bd1260c8008c95/mediapipe-1.5.0-py3-none-manylinux_2_28_x86_64.whl',
    '1d1b1ef3be8037627342b19cfb8b16e482a406850d8c3f8439664b59774b6223',
  ],
  [
    'target/runtime/lite.zip',
    pypi +
      '68/ea/3a8ed4e44849d5f5b8364073ed32ded4322b35c22bd1242c846860c53ad1/ai_edge_litert-2.5.0-cp312-cp312-manylinux_2_27_x86_64.whl',
    '6d3ece7af6b2bb80442740f0c7f65da4947501528ff34bce819abe1ac0f8300c',
  ],
]
const native = process.platform === 'win32'
function extract(file: string) {
  const contents = unzipSync(readFileSync(file), {
    filter: (entry) =>
      /\/(libmediapipe\.(dll|so)|dxcompiler\.dll|libLiteRt\.(dll|so)|libLiteRtWebGpuAccelerator\.dll|LICENSE[^/]*|NOTICE[^/]*)$/i.test(
        entry.name,
      ),
  })
  for (const [name, bytes] of Object.entries(contents)) {
    const dest = /\.(dll|so)$/.test(name) ? basename(name) : basename(file) + '-' + basename(name)
    writeFileSync(join('target/runtime', dest), bytes)
  }
}
const downloads = process.env.GHOLA_MODEL_CACHE || '.'
function fetchTo(part: string, name: string, url: string) {
  const cache = join(downloads, name)
  if (existsSync(cache)) copyFileSync(cache, part)
  else execFileSync('curl', ['-fsSL', '--retry', '3', '-o', part, url], { stdio: 'inherit' })
}
const runtime = 'target/runtime/'
const [library, copies] = native
  ? ['bin/libturbojpeg.dll', ['libturbojpeg.dll']]
  : ['lib/libturbojpeg.so.0.5.0', ['libturbojpeg.so.0', 'libturbojpeg.so']]
function unpack(file: string) {
  execFileSync('tar', ['-xf', file, '-C', runtime, library, 'share/licenses'])
  for (const copy of copies) copyFileSync(runtime + library, runtime + copy)
}
async function prepare([name, url, digest]: string[]) {
  const src = existsSync(name) ? name : name + '.part'
  if (src !== name) fetchTo(src, name, url)
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(src)) hash.update(chunk)
  if (hash.digest('hex') !== digest) throw Error('Checksum mismatch ' + src)
  if (src !== name) renameSync(src, name)
  if (name.endsWith('.tgz')) unpack(name)
  if (name.endsWith('.zip')) extract(name)
}
mkdirSync('target/runtime', { recursive: true })
// `libraries` or `models` fetches only that part.
const part = process.argv[2]
const files = [
  ...(part === 'models' ? [] : native ? windows : linux),
  ...(part === 'libraries' ? [] : models),
]
Promise.all(files.map(prepare)).catch((error) => {
  console.error(error)
  process.exitCode = 1
})
