import { stabilize } from './stabilize.js'
import { fast } from './fast.js'
import { sample, neutral } from './core.js'
type ResultProfile = {
  pair: number[][]
  baseline?: number
  demo?: number
  ranges: unknown[]
  metrics: {
    instant: number
    precision: number
    frames: number[][]
    relative: number
    change: number
  }
}
type Settings = { label: string; ranges: unknown[]; profile: Partial<ResultProfile> | null }
type Review = {
  shape: string
  choice: number
  reason: string
  lens: number
  scores: number[][][]
  packets: string[][]
}
import { alignment, projector } from './overlay.js'
import { createViewer } from './mesh.js'
import { $, type Packet } from './dom.js'
const paths: Record<string, string> = {
  lock: 'M6 10h12v11H6z M8 10V7a4 4 0 0 1 8 0v3 M12 14v3',
  mesh: 'M12 2 3 7v10l9 5 9-5V7z M3 7l9 5 9-5 M12 12v10 M7.5 4.5l9 5v10 M16.5 4.5l-9 5v10 M3 12l9 5 9-5',
  reset: 'M3 4v6h6 M3 10a9 9 0 1 1 2 8',
  play: 'M6 3v18l15-9z',
  stop: 'M5 5h14v14H5z',
  orbit: 'M3 12a9 5 0 1 1 9 5 M9 14l3 3-3 3 M3 12l-2-3 M3 12l3-2',
  minus: 'M5 12h14',
  plus: 'M5 12h14 M12 5v14',
  camera: 'M3 6h4l2-3h6l2 3h4v14H3z M16 13a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
  upload: 'M12 15V3 M7 8l5-5 5 5 M4 14v6h16v-6',
}
function icon(k: string) {
  return (
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' +
    paths[k] +
    '"/></svg>'
  )
}
document.querySelectorAll('i').forEach((i) => (i.innerHTML = icon(i.dataset.icon!)))
const status = (s: string) => ($('#status').textContent = s)
let timer: number
function notify(message: string) {
  clearTimeout(timer)
  $('#message').textContent = message
  $('#message').hidden = false
  timer = setTimeout(() => ($('#message').hidden = true), 5000)
}
async function get(path: string, body?: BodyInit) {
  const response = await fetch(
    path,
    body
      ? {
          method: 'POST',
          body,
          headers: path === '/track' ? { 'X-Ranges': JSON.stringify(ranges) } : {},
        }
      : undefined,
  )
  if (!response.ok)
    throw Error(response.status === 422 ? await response.text() : 'Could not process this frame.')
  const data = new Float32Array(await response.arrayBuffer()) as Packet
  if (response.headers.has('X-Aperture')) {
    data.gap = Number(response.headers.get('X-Aperture'))
    data.baseline = profile?.baseline
  }
  return data
}
let lens = 1.25,
  undo: (Settings & { data: Packet; lens: number }) | null,
  auto = false,
  checks: Blob[] = [],
  lastCheck: Blob | null,
  total = 12
let previous: Packet,
  profile: Partial<ResultProfile> | null,
  ranges: unknown[] = [],
  viewer: Awaited<ReturnType<typeof createViewer>>,
  selection = 1,
  generation = 0,
  stream: MediaStream | null,
  playing = false
const video = $('video'),
  source = $('#source'),
  play = $('#play'),
  camera = $('#camera')
function busy(state: boolean) {
  $('#overlay').disabled = $('#auto').disabled = state
  document
    .querySelectorAll<HTMLButtonElement>('aside button')
    .forEach((btn) => (btn.disabled = state))
}
function choose(index: number, src: string, label: string) {
  lens = 1.25
  undo = null
  $('#refined').hidden = true
  selection = index
  ranges = []
  profile = null
  $('#reopen').hidden = true
  if (source.src.startsWith('blob:')) URL.revokeObjectURL(source.src)
  source.src = src
  $('.backdrop').src = src
  source.alt = label
  $('#mode').textContent = label
  document
    .querySelectorAll('#samples button')
    .forEach((b, j) => b.setAttribute('aria-pressed', String(index === j + 1)))
  $('#amount').value = '100'
  updateAmount()
  status('Identity fitted')
}
const align = alignment(() => ({ video, previous, ranges, lens, baseline: profile?.baseline }))
$('#overlay').onclick = () => {
  if (!stream) return
  if (align.active) {
    align.close()
    track(++generation)
  } else {
    ++generation
    align.open()
  }
}
function stop() {
  align.close()
  $('#overlay').hidden = true
  ++generation
  if (stream) stream.getTracks().forEach((t) => t.stop())
  stream = video.srcObject = null
  video.hidden = $('#live').hidden = $('#fit').hidden = $('#quality').hidden = true
  source.hidden = play.hidden = false
  camera.innerHTML = icon('camera') + 'Use camera'
  play.innerHTML = icon('play') + 'Play motion'
  play.setAttribute('aria-pressed', String(false))
  $('#detail').textContent = 'Set to 0% for the neutral face.'
  playing = false
  viewer.pose()
  status('Identity fitted')
}
async function load(i: number) {
  stop()
  busy(true)
  try {
    viewer.set((previous = await sample(i)))
    choose(i, 'image_0' + i + '.jpg', 'Sample 0' + i)
  } catch (e) {
    notify(e instanceof Error ? e.message : String(e))
  } finally {
    busy(false)
  }
}
function scaled(
  image: CanvasImageSource,
  width: number,
  height: number,
  limit: number,
  canvas = document.createElement('canvas'),
) {
  const scale = Math.min(1, limit / Math.max(width, height))
  const w = Math.round(width * scale),
    h = Math.round(height * scale)
  if (canvas.width !== w) canvas.width = w
  if (canvas.height !== h) canvas.height = h
  canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height)
  return canvas
}
function encode(image: CanvasImageSource, width: number, height: number, limit = 1280) {
  const canvas = scaled(image, width, height, limit)
  return new Promise<Blob>((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(Error('Encoding failed'))), 'image/jpeg', 0.94),
  )
}
async function fit(blob: Blob, label: string, path = '/fit') {
  status(path === '/camera-fit' ? 'Refining facial proportions…' : 'Fitting identity…')
  viewer.set((previous = await get(path, blob)))
  choose(0, URL.createObjectURL(blob), label)
}
const updateAmount = ($('#amount').oninput = () => {
  const k = +$('#amount').value
  $('#percent').value = k + '%'
  $('#amount').style.background = 'linear-gradient(to right,#175eef ' + k + '%,#dbe6f5 ' + k + '%)'
  viewer.amount(k / 100)
})
$('#photo').onclick = () => $('#file').click()
$('#file').onchange = async (e) => {
  const file = $('#file').files?.[0]
  if (!file) return
  stop()
  busy(true)
  try {
    const bitmap = await createImageBitmap(file)
    const blob = await encode(bitmap, bitmap.width, bitmap.height)
    bitmap.close()
    await fit(blob, 'My photo')
  } catch (error) {
    notify(String(error))
    status('Previous fit kept')
  } finally {
    busy(false)
    $('#file').value = ''
  }
}
play.onclick = async () => {
  if (playing) {
    stop()
    return
  }
  const token = ++generation
  playing = true
  play.setAttribute('aria-pressed', String(true))
  play.innerHTML = icon('stop') + 'Stop motion'
  status('Motion preview')
  $('#detail').textContent = 'Synthetic motion · Identity locked'
  const start = performance.now()
  while (token === generation) {
    const t = performance.now()
    try {
      const data = await sample(selection || 1, Math.floor((t - start) / 100))
      if (token === generation) viewer.pose(data)
    } catch (e) {
      if (token === generation) {
        stop()
        notify(e instanceof Error ? e.message : String(e))
      }
      return
    }
    await new Promise((r) => setTimeout(r, Math.max(1, 100 - performance.now() + t)))
  }
}
const capture = (limit: number) => encode(video, video.videoWidth, video.videoHeight, limit)
const liveCanvas = document.createElement('canvas')
async function drive(path: string) {
  if (path !== '/track') return get(path, await capture(640))
  return fast(
    scaled(video, video.videoWidth, video.videoHeight, 640, liveCanvas),
    ranges,
    profile?.baseline,
  )
}
async function track(token: number) {
  let update = stabilize()
  while (token === generation) {
    try {
      const path = $('#quality').value
      const time = video.currentTime
      const data = await drive(path)
      if (token !== generation) return
      if (path !== $('#quality').value) {
        update = stabilize()
        continue
      }
      if (path === '/track') update(data, time)
      else update = stabilize()
      viewer.pose(data, path === '/regress')
      status(selection ? 'Sample · Fit your face' : 'Live · Identity locked')
    } catch (e) {
      update = stabilize()
      if (token === generation) status('Looking for face…')
    }
    await new Promise((r) => setTimeout(r, 20))
  }
}
const fitCamera = ($('#fit').onclick = async () => {
  align.close()
  const token = ++generation
  busy(true)
  try {
    await fit(await capture(1280), 'Camera fit', '/camera-fit')
  } catch (e) {
    notify(e instanceof Error ? e.message : String(e))
  } finally {
    busy(false)
    if (stream) track(token)
  }
})
camera.onclick = async () => {
  if (stream) {
    stop()
    return
  }
  stop()
  busy(true)
  try {
    stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: 'user', width: { ideal: 1280 } },
      audio: false,
    })
    video.srcObject = stream
    await video.play()
    stream.getVideoTracks()[0].onended = () => {
      if (stream) stop()
    }
    video.hidden = $('#live').hidden = $('#fit').hidden = $('#quality').hidden = false
    source.hidden = play.hidden = true
    $('#overlay').hidden = false
    camera.innerHTML = icon('stop') + 'Stop camera'
    $('#detail').textContent =
      'Face forward with a relaxed jaw for Fit current face. Fast mode estimates motion from landmarks.'
    if (selection) await fitCamera()
    else track(++generation)
  } catch (e) {
    stop()
    notify('Camera unavailable. Check browser permissions or choose a photo.')
  } finally {
    busy(false)
  }
}
window.addEventListener('pagehide', () => {
  if (stream || playing) stop()
})
for (let i = 1; i <= 4; i++) {
  const button = document.createElement('button')
  button.innerHTML = '<img src="image_0' + i + '.jpg" alt="Sample 0' + i + '">'
  button.onclick = () => load(i)
  $('#samples').append(button)
}
busy(true)
try {
  viewer = await createViewer($('#viewer'))
  await load(1)
} catch (e) {
  console.error(e)
  status('Viewer unavailable')
  notify('Open this page in a WebGL-enabled browser.')
}

// Precision state is scoped to this tab unless the user explicitly saves.
// Preserve the original storage namespace across the Ghola rename.
const dialog = $('#guide'),
  feed = $('#feed'),
  key = 'forma.precision.1'
let comparison: { result: ResultProfile; meshes: Packet[] } | null,
  ws: WebSocket | null,
  session = 0,
  pending = false,
  step = 0
const instructions = [
  'Front view',
  'Left view',
  'Right view',
  'Chin up',
  'Chin down',
  'Left and down',
  'Right and up',
  'Smile',
  'Open jaw',
  'Pursed lips',
  'Blink',
  'Raised brows',
]
function release() {
  ;(feed.srcObject as MediaStream | null)?.getTracks().forEach((t) => t.stop())
  feed.srcObject = null
}
function cancel() {
  checks = []
  lastCheck = null
  clearTimeout(stale)
  session++
  release()
  ws?.close()
  ws = null
  dialog.close()
}
function storage() {
  let saved = false
  try {
    saved = !!localStorage.getItem(key)
  } catch {}
  $('#restore').hidden = $('#forget').hidden = $('#remove').hidden = !saved
}
$('#precision').onclick = () => {
  auto = false
  $('#autoIntro').hidden = true
  stop()
  storage()
  $('#intro').hidden = false
  $('#capture').hidden = true
  $('#demo').textContent = 'Try synthetic demo · Sample 0' + (selection || 1)
  dialog.showModal()
}
$('#cancel').onclick = cancel
dialog.oncancel = cancel
window.addEventListener('pagehide', cancel)
function failure(msg: string) {
  checks = []
  lastCheck = null
  clearTimeout(stale)
  $('#meters').hidden = true
  session++
  release()
  ws?.close()
  $('#intro').hidden = $('.feed').hidden = $('#skip').hidden = true
  $('#capture').hidden = $('#retry').hidden = false
  $('#instruction').textContent = 'Calibration paused'
  $('#feedback').textContent = msg
}
let stale: number,
  skipQueued = false
type Guidance = {
  hint: string
  ready?: boolean
  hold?: number
  captured?: boolean
  turn?: number[]
  tilt?: number[]
  strength?: number[]
}
function meters(info: Guidance) {
  const strength = !!info.strength
  for (const id of ['turn', 'tilt', 'strength'] as const) {
    const row = $('#' + id)
    row.hidden = (id === 'strength') !== strength
    const axis = info[id]
    row.classList.toggle('untracked', !axis)
    if (!axis) continue
    const [value, goal, half] = axis
    const range = id === 'turn' ? 40 : 32
    const pos = (n: number) =>
      Math.max(0, Math.min(100, 100 * (strength ? n : (1 + n / range) / 2)))
    const left = strength ? pos(goal) : pos(goal - half)
    row.style.setProperty('--start', left + '%')
    row.style.setProperty('--width', (strength ? 100 : pos(goal + half)) - left + '%')
    row.style.setProperty('--marker', pos(value) + '%')
  }
}
function showGuide(info: Guidance) {
  clearTimeout(stale)
  const active = step < total && !$('.feed').hidden && dialog.open
  $('#meters').hidden = !active
  if ($('#feedback').textContent !== info.hint) $('#feedback').textContent = info.hint
  $('#oval').classList.toggle('ready', !!info.ready)
  if (!active) return
  meters(info)
  $('#stability').hidden = step >= 7
  const pct = info.hold || 0
  $('#hold').setAttribute('aria-valuenow', String(pct))
  $('#hold b').style.width = pct + '%'
  $('#holdPercent').textContent = pct + '%'
  if (!info.captured && info.hint !== 'Checking camera signal…' && feed.srcObject)
    stale = setTimeout(() => showGuide({ hint: 'Checking camera signal…' }), 1500)
}
function stepLabel() {
  $('#step').textContent =
    step < total
      ? (step < 5 ? 'Identity' : step < 7 ? 'Check views' : 'Fast motion') +
        '   ·   ' +
        (step + 1) +
        ' / ' +
        total
      : 'Camera off   ·   Fitting 5 views'
}
function promptStep() {
  $('progress').max = total
  stepLabel()
  $('progress').value = step
  $('#instruction').textContent =
    auto && step === 7 ? 'Checking alignment…' : instructions[step] || 'Solving shared identity…'
  skipQueued = false
  showGuide({
    hint:
      auto && step === 7
        ? 'Comparing both check angles locally'
        : step < 7
          ? 'Relax your mouth and keep your eyes open'
          : step < 12
            ? 'Face forward and try the expression'
            : 'Running Google FirstOrderFitter on this device.',
  })
  $('#skip').hidden = auto || step < 7 || step >= 12
  $('#skip').disabled = false
  $('#oval').classList.remove('ready')
  if (step === total) {
    release()
    $('.feed').hidden = true
  }
}
async function submit(token: number) {
  if (token !== session || pending || !feed.srcObject || step >= total) return
  pending = true
  let blob: Blob
  try {
    blob = await encode(feed, feed.videoWidth, feed.videoHeight, 960)
  } catch {
    if (token === session) failure('No image received. Check your camera.')
    return
  }
  sendFrame(token, blob)
}
function sendFrame(token: number, blob: Blob) {
  if (token === session && ws?.readyState === 1) {
    if (auto && step >= 5) lastCheck = blob
    ws!.send(blob)
  }
}
$('#skip').onclick = () => {
  if (step < 7 || step >= total) return
  $('#skip').disabled = true
  if (pending) {
    skipQueued = true
    return
  }
  pending = true
  ws!.send('skip')
}
$('#retry').onclick = () => {
  cancel()
  $(auto ? '#auto' : '#precision').click()
}
function captured(info: Guidance & { step?: number }) {
  showGuide({ ...info, hint: '✓ Captured', ready: true, hold: 100 })
  if (auto && step >= 5) {
    if (lastCheck) checks.push(lastCheck)
    lastCheck = null
  }
  if (info.step === total) release()
  if (auto && info.step === 7) {
    step = 7
    promptStep()
    return true
  }
}
async function advance(info: Guidance & { step?: number }, token: number) {
  if (info.step !== undefined) {
    $('#skip').disabled = true
    if (info.captured) {
      if (captured(info)) return
      await new Promise<void>((resolve) => setTimeout(resolve, 450))
      if (token !== session) return
    }
    step = info.step
    promptStep()
  } else {
    if (skipQueued) {
      pending = true
      ws!.send('skip')
      return
    }
    showGuide(info)
  }
  if (step < total) setTimeout(() => submit(token), info.step !== undefined ? 350 : 145)
}
$('#begin').onclick = async () => {
  const token = ++session
  total = auto ? 7 : 12
  $('#autoIntro').hidden = true
  step = 0
  pending = false
  $('#intro').hidden = $('#retry').hidden = true
  $('#capture').hidden = $('.feed').hidden = false
  promptStep()
  try {
    const media = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: 'user', width: { ideal: auto ? 1280 : 640 } },
      audio: false,
    })
    if (token !== session) {
      media.getTracks().forEach((t) => t.stop())
      return
    }
    feed.srcObject = media
    await feed.play()
    if (token !== session) return
    media.getVideoTracks()[0].onended = () => {
      if (token === session) failure('Camera disconnected.')
    }
    ws = new WebSocket('ws://' + location.host + '/guide' + (auto ? '?auto=1' : ''))
    ws!.onopen = () => {
      if (token !== session) return
      if (auto) ws!.send(new Blob([new Float32Array([lens]), previous.subarray(0, meshSize)]))
      setTimeout(() => submit(token), 400)
    }
    ws!.onclose = () => {
      if (token === session) failure('Local connection closed. Please retry.')
    }
    ws!.onmessage = async (e) => {
      if (token !== session) return
      const info = JSON.parse(e.data)
      pending = false
      if (info.error) return failure(info.error)
      if (info.refinement) {
        ws!.onclose = null
        const images = checks
        cancel()
        return preview(info.refinement, images)
      }
      if (info.pair) {
        ws!.onclose = null
        return review(info, token)
      }
      if (info.elapsed) {
        $('#feedback').textContent =
          'Optimizing identity, pose and expression · ' + info.elapsed + ' s'
        return
      }
      await advance(info, token)
    }
  } catch (e) {
    if (token === session) failure('Camera unavailable. Check permission or try the demo.')
  }
}
$('#demo').onclick = async () => {
  const token = ++session
  try {
    const demo = selection || 1
    const data = await (await fetch('/demo/' + demo)).json()
    if (token === session) await review({ ...data, demo }, token)
  } catch {
    if (token === session) failure('Sample unavailable.')
  }
}
function switchView(which: number) {
  const tags = [...$('#tags').children] as HTMLElement[]
  tags[0].hidden = which === 1
  tags[1].hidden = which === 0
  ;['#onlyA', '#onlyB', '#both'].forEach((s, i) =>
    $(s).setAttribute('aria-pressed', String(i === which)),
  )
  if (which === 2) viewer.compare(comparison!.meshes)
  else {
    viewer.compare(null)
    viewer.set(comparison!.meshes[which])
  }
}
$('#onlyA').onclick = () => switchView(0)
$('#onlyB').onclick = () => switchView(1)
$('#both').onclick = () => switchView(2)
async function review(result: ResultProfile, token: number) {
  try {
    const meshes = await Promise.all(result.pair.map(neutral))
    if (token !== session) return
    cancel()
    storage()
    comparison = { result, meshes }
    const m = result.metrics
    $('#standard').hidden = true
    $('#review').hidden = $('#tags').hidden = false
    $('#kind').textContent =
      (result.demo ? 'Synthetic sample 0' + result.demo : 'Personal calibration') +
      ' · Neutral face, matched view and scale. Drag to rotate both heads.'
    $('#counts').textContent = '5 fitting views · ' + m.frames.length + ' separate test views'
    $('#scoreA').textContent = m.instant.toFixed(3) + '%'
    $('#scoreB').textContent = m.precision.toFixed(3) + '%'
    const bars = document.querySelectorAll<HTMLElement>('.bar b')
    ;[m.instant, m.precision].forEach(
      (v, i) => (bars[i].style.width = (100 * v) / Math.max(m.instant, m.precision) + '%'),
    )
    $('#diff').style.color = m.change <= 0 ? '#087755' : '#ac4835'
    $('#diff').textContent =
      (m.change > 0 ? '+' : '') +
      m.change.toFixed(3) +
      ' pp  (' +
      (m.relative > 0 ? '+' : '') +
      m.relative.toFixed(1) +
      '%)'
    $('#worse').textContent =
      'Higher error in ' +
      m.frames.filter(([a, b]) => b > a).length +
      ' of ' +
      m.frames.length +
      ' test views.'
    $('#scores').textContent =
      '    A       B      Δ pp\n' +
      m.frames
        .map(
          ([a, b], i) =>
            String(i + 1).padStart(2) +
            '  ' +
            a.toFixed(3) +
            '   ' +
            b.toFixed(3) +
            '  ' +
            (b > a ? '+' : '') +
            (b - a).toFixed(3),
        )
        .join('\n')
    $('#save').textContent = 'Save both fits on device'
    $('#kind').textContent += result.ranges?.length
      ? ' Fast ranges captured: ' + result.ranges.filter(Boolean).length + ' of 5.'
      : ''
    status('Neutral comparison')
    $('#reset').click()
    switchView(2)
    $('aside').scrollTop = 0
    if (innerWidth <= 740) $('#stage').scrollIntoView()
  } catch {
    if (token === session) failure('Could not load both shapes. Please retry.')
  }
}
function finish(which: number | null) {
  const { result, meshes } = comparison!
  comparison = null
  $('#standard').hidden = false
  $('#review').hidden = $('#tags').hidden = true
  viewer.compare(null)
  $('#reset').click()
  const data = which === null ? previous : meshes[which]
  viewer.set(data)
  if (which !== null) {
    choose(
      0,
      result.demo ? '/front' + result.demo + '.jpg' : '/next/profile.svg',
      which ? 'Precision' : 'Instant',
    )
    profile = result
    ranges = which ? result.ranges : []
    $('#reopen').hidden = false
    previous = data
  }
  status('Identity fitted')
  $('aside').scrollTop = 0
}
$('#keep').onclick = () => finish(1)
$('#revert').onclick = () => finish(0)
$('#discard').onclick = () => finish(null)
$('#reopen').onclick = () => {
  stop()
  review(profile as ResultProfile, ++session)
}
$('#save').onclick = () => {
  try {
    if (localStorage.getItem(key) && !confirm('Replace the saved fits in this browser?')) return
    localStorage.setItem(key, JSON.stringify(comparison!.result))
    $('#save').textContent = 'Saved in this browser'
    storage()
  } catch {
    notify('Storage unavailable. Profile kept in this tab only.')
  }
}
$('#restore').onclick = () => review(JSON.parse(localStorage.getItem(key)!), ++session)
$('#remove').onclick = $('#forget').onclick = () => {
  localStorage.removeItem(key)
  $('#save').textContent = 'Save both fits on device'
  storage()
}

// Only the derived neutral mesh and calibration parameters may be saved.
const meshSize = 17821 * 3 + 12,
  fitKey = 'ghola.refined.1'
const inspector = $('#inspectFit')
const decodeFit = (text: string) =>
  new Float32Array(Uint8Array.from(atob(text), (c) => c.charCodeAt(0)).buffer)
function encodeFit(mesh: Packet) {
  const bytes = new Uint8Array(mesh.buffer, mesh.byteOffset, meshSize * 4)
  let text = ''
  for (let i = 0; i < bytes.length; i += 8192)
    text += String.fromCharCode(...bytes.subarray(i, i + 8192))
  return btoa(text)
}
function savedFit() {
  let saved = false
  try {
    saved = !!localStorage.getItem(fitKey)
  } catch {}
  $('#loadFit').hidden = $('#deleteFit').hidden = !saved
}
savedFit()
$('#auto').onclick = () => {
  if (selection) {
    notify('Use Fit current face first.')
    return
  }
  stop()
  auto = true
  $('#intro').hidden = $('#capture').hidden = true
  $('#autoIntro').hidden = false
  $('#autoBegin').disabled = false
  dialog.showModal()
}
$('#autoBegin').onclick = () => {
  $('#autoBegin').disabled = true
  $('#begin').click()
}
function applyFit(data: Packet, f: number, settings: Settings) {
  previous = data
  lens = f
  ranges = settings.ranges
  profile = settings.profile
  $('#mode').textContent = settings.label
  $('#refined').hidden = !undo
  $('#reopen').hidden = !profile?.pair
  $('#reset').click()
  viewer.set(previous)
  status('Identity fitted')
}
function neutralFit(mesh: Packet) {
  if (mesh.length !== meshSize || !mesh.every(Number.isFinite)) throw Error('Invalid mesh')
  const data = new Float32Array(meshSize + 27 + 17821 * 3)
  data.set(mesh)
  for (let i = 0; i < 3; i++) data.set([1, 0, 0, 0, 1, 0, 0, 0, 1], meshSize + i * 9)
  return data
}
$('#undoFit').onclick = () => {
  stop()
  if (!undo) return
  const old = undo
  undo = null
  applyFit(old.data, old.lens, old)
  notify('Previous fit restored in this tab.')
}
$('#saveFit').onclick = () => {
  try {
    if (localStorage.getItem(fitKey) && !confirm('Replace the saved refinement?')) return
    localStorage.setItem(
      fitKey,
      JSON.stringify({ mesh: encodeFit(previous), lens, ranges, baseline: profile?.baseline }),
    )
    savedFit()
    notify('Refined fit saved on this device. Precision profiles are separate.')
  } catch {
    notify('Storage unavailable. Fit kept in this tab.')
  }
}
$('#loadFit').onclick = () => {
  try {
    const saved = JSON.parse(localStorage.getItem(fitKey)!)
    const mesh = neutralFit(decodeFit(saved.mesh))
    if (!(saved.lens >= 1 && saved.lens <= 1.6)) throw Error()
    stop()
    choose(0, '/next/profile.svg', 'Refined')
    applyFit(mesh, saved.lens, {
      label: 'Refined',
      ranges: saved.ranges,
      profile: { baseline: saved.baseline },
    })
  } catch {
    notify('Could not load that refinement.')
  }
}
$('#deleteFit').onclick = () => {
  if (confirm('Delete the saved refinement from this browser?')) {
    localStorage.removeItem(fitKey)
    savedFit()
  }
}
let previewRender: Awaited<ReturnType<typeof projector>>
function explain(result: Review, means: number[][], labels: string[]) {
  const { choice, scores } = result
  // Explain which comparator ruled out a change even when the averages improve.
  function worseRegion(i: number, j: number) {
    for (const [k, region] of ['cheek', 'jaw', 'landmark'].entries()) {
      const delta = means[i][k] - means[j][k]
      const worst = Math.max(...scores[i].map((row, index) => row[k] - scores[j][index][k]))
      const individual = delta <= [0.25, 0.35, 0.025][k]
      if (individual && worst <= [0.75, 1, 0.06][k]) continue
      return (
        labels[i] +
        ' raised ' +
        region +
        ' error by ' +
        (individual ? worst : delta).toFixed(2) +
        ' points' +
        (individual ? ' on one view' : '') +
        ' vs ' +
        labels[j].toLowerCase() +
        '.'
      )
    }
  }
  if (choice !== 2) {
    const failed = []
    for (const [i, j] of [
      [1, 0],
      [2, 0],
      [2, 1],
    ]) {
      if (i === choice) continue
      const reason = worseRegion(i, j)
      if (reason) failed.push(reason)
    }
    if (failed.length && result.reason.match(/increased/g)?.length === failed.length) {
      $('#reason').textContent = failed.join(' ')
    }
  }
}
async function preview(result: Review, images: Blob[]) {
  const ticket = session
  const bitmaps: ImageBitmap[] = []
  const canvases = [...inspector.querySelectorAll('canvas')]
  const angle = $('#checkAngle'),
    alpha = $('#previewAlpha')
  function clear() {
    for (const b of bitmaps) b.close()
    for (const c of canvases) c.width = 1
    $('#acceptFit').onclick = angle.onchange = alpha.oninput = null
    $('#inspectFit tbody').replaceChildren()
    inspector.onclose = null
    $('#discardFit').onclick = null
  }
  try {
    previewRender ??= await projector()
    for (const blob of images) bitmaps.push(await createImageBitmap(blob))
    images.length = 0
    if (ticket !== session) {
      clear()
      return
    }
    const { choice, scores } = result
    const labels = ['Original', 'Camera only', 'Camera + shape']
    const candidate = decodeFit(result.shape)
    const means = scores.map((pair) => pair[0].map((x, k) => (x + pair[1][k]) / 2))
    const show = choice || 1
    let variant = show
    const rows = $('#inspectFit tbody')
    function populate() {
      for (let k = 0; k < 3; k++) {
        const tr = rows.insertRow()
        const cell = tr.insertCell()
        if (k) {
          const btn = document.createElement('button')
          btn.textContent = labels[k]
          btn.onclick = () => {
            variant = k
            draw()
          }
          cell.append(btn)
        } else cell.textContent = labels[k]
        for (const value of means[k]) tr.insertCell().textContent = value.toFixed(3) + '%'
      }
    }
    function draw() {
      const i = angle.selectedIndex,
        img = bitmaps[i]
      const w = img.width,
        h = img.height
      canvases.forEach((canvas, j) => {
        const k = j ? variant : 0
        const wire = previewRender(
          k === 2 ? candidate : previous,
          decodeFit(result.packets[i][k]),
          1,
          w,
          h,
        )
        canvas.width = w * 2
        canvas.height = h * 2
        const ctx = canvas.getContext('2d')!
        ctx.drawImage(img, 0, 0, w * 2, h * 2)
        ctx.globalAlpha = +alpha.value / 100
        ctx.drawImage(wire, 0, 0)
      })
      $('#variant').textContent = labels[variant]
      $('#acceptFit').textContent =
        variant !== choice
          ? 'Show recommendation'
          : choice === 1
            ? 'Accept camera only'
            : 'Accept camera + shape'
      ;[...rows.querySelectorAll('button')].forEach((btn, k) =>
        btn.setAttribute('aria-pressed', String(variant === k + 1)),
      )
      $('#changes').textContent =
        labels[variant] +
        ' vs original · ' +
        means[variant]
          .map((x, k) => {
            const diff = x - means[0][k]
            return ['cheek', 'jaw', 'landmarks'][k] + ' ' + (diff > 0 ? '+' : '') + diff.toFixed(3)
          })
          .join(' / ') +
        ' percentage points'
    }
    $('#decision').textContent = [
      'Keep your current fit',
      'Adjust the camera only',
      'Refine your face shape',
    ][choice]
    $('#reason').textContent = result.reason
    explain(result, means, labels)
    populate()
    angle.selectedIndex = 0
    alpha.value = '62'
    angle.onchange = alpha.oninput = draw
    $('#discardFit').onclick = () => inspector.close()
    $('#acceptFit').hidden = !choice
    $('#acceptFit').textContent = choice === 1 ? 'Accept camera only' : 'Accept camera + shape'
    $('#acceptFit').onclick = () => {
      if (variant !== choice) {
        variant = choice
        draw()
        return
      }
      if (!choice) return
      undo = { data: previous, lens, ranges, profile, label: $('#mode').textContent }
      applyFit(neutralFit(choice === 2 ? candidate : previous.subarray(0, meshSize)), result.lens, {
        label: 'Refined',
        ranges,
        profile,
      })
      inspector.close()
      $('aside').scrollTop = 0
      notify('Applied in this tab. Use camera → Camera overlay to check it live.')
    }
    inspector.onclose = clear
    draw()
    inspector.showModal()
  } catch (e) {
    clear()
    notify('Preview unavailable. Original fit kept.')
  }
}
window.addEventListener('pagehide', () => inspector.close())
