import { stabilizeClip } from './stabilize.js'
import { $ as main, type Packet } from './dom.js'
import { createViewer } from './mesh.js'
const dialog = main('#pilotDialog'),
  root = main('#sampleRoot').attachShadow({ mode: 'open' })
const $ = (id: string) => root.querySelector<HTMLInputElement>('#' + id)!
let ready: Promise<void>, film: HTMLVideoElement
async function load() {
  root.innerHTML = await (await fetch('/next/pilot.html')).text()
  film = root.querySelector('video')!
  $('exit').onclick = () => dialog.close()
  const data = async (file: string) =>
    new Float32Array(await (await fetch('/' + file + '.bin')).arrayBuffer())
  const [viewer, base, motion] = await Promise.all([
    createViewer($('mesh'), true),
    data('neutral'),
    data('motion'),
    film.readyState >= 2
      ? null
      : new Promise((ok, no) => {
          film.onloadeddata = ok
          film.onerror = no
        }),
  ])
  viewer.set(base)
  const size = motion.length / 241
  stabilizeClip(motion, size)
  function draw(t: number) {
    const i = Math.max(0, Math.min(240, Math.floor(t * 24 + 0.0001)))
    const frame: Packet = motion.subarray(i * size, (i + 1) * size - 1)
    frame.gap = motion[(i + 1) * size - 1]
    viewer.sample(frame)
    $('seek').value = String(i)
    $('time').textContent = '0:' + String(Math.floor(i / 24)).padStart(2, '0') + ' / 0:10'
  }
  function tick(_: number, meta: VideoFrameCallbackMetadata) {
    draw(meta.mediaTime)
    film.requestVideoFrameCallback(tick)
  }
  film.requestVideoFrameCallback(tick)
  film.onplay = () => ($('toggle').textContent = 'Pause')
  film.onpause = () => ($('toggle').textContent = 'Play')
  film.onseeked = () => draw(film.currentTime)
  $('toggle').onclick = () => (film.paused ? film.play() : film.pause())
  $('restart').onclick = () => {
    film.currentTime = 0
    film.play()
  }
  $('seek').oninput = () => {
    film.pause()
    film.currentTime = Number($('seek').value) / 24
  }
  $('toggle').disabled = $('restart').disabled = $('seek').disabled = false
  $('toggle').textContent = 'Play'
  draw(0)
}
main('#pilot').onclick = async () => {
  if (!main('video').hidden || main('#play').getAttribute('aria-pressed') === 'true') {
    main('#detail').textContent = 'Stop the camera or motion before opening the sample.'
    return
  }
  dialog.showModal()
  dialog.scrollTop = 0
  if ($('wire')?.getAttribute('aria-pressed') === 'false') $('wire').click()
  try {
    await (ready ??= load())
    if (dialog.open) {
      film.currentTime = 0
      await film.play()
    }
  } catch (e) {
    console.error(e)
    root.querySelector('p')!.textContent =
      'The sample could not load. Exit and refresh to try again.'
  }
}
dialog.onclose = () => film?.pause()
