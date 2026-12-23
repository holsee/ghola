import * as T from '/three.js'
import { makeContact } from './contact.js'
import { $, type Packet } from './dom.js'

export async function projector() {
  const [topo, map] = await Promise.all(
    ['/topology.json', '/next/contact.json'].map(async (u) => (await fetch(u)).json()),
  )
  const n = topo.colors.length,
    contact = makeContact(map, n)
  const renderer = new T.WebGLRenderer({ alpha: true, antialias: true })
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(45, 1, 0.01, 5)
  const coord = new T.BufferAttribute(new Float32Array(n * 3), 3)
  const surface = new T.BufferGeometry(),
    wire = new T.BufferGeometry()
  surface.setAttribute('position', coord)
  surface.setIndex(topo.tri)
  wire.setAttribute('position', coord)
  wire.setIndex(topo.edge)
  const depth = new T.Mesh(
    surface,
    new T.MeshBasicMaterial({
      side: T.DoubleSide,
      colorWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
    }),
  )
  const grid = new T.LineSegments(wire, new T.LineBasicMaterial({ color: 0x55f5ff, depthWrite: false }))
  depth.frustumCulled = grid.frustumCulled = false
  depth.renderOrder = -1
  scene.add(depth, grid)
  const rot = new T.Matrix3(),
    p = new T.Vector3(),
    pivot = new T.Vector3()
  const eyes = [0, 1].map(() => new T.Matrix3())
  return (base: Packet, packet: Packet, k: number, w: number, h: number) => {
    const motion: Packet = packet.subarray(13)
    motion.gap = packet.gap
    motion.baseline = packet.baseline
    contact.update(base, motion, motion, k)
    rot.fromArray(packet).transpose()
    eyes.forEach((m, i) => m.fromArray(motion, 9 + i * 9).transpose())
    for (let i = 0; i < n; i++) {
      const j = 3 * i
      p.fromArray(base, j)
      p.x += k * motion[27 + j]
      p.y += k * motion[28 + j] + contact.y[i]
      p.z += k * motion[29 + j] + contact.z[i]
      for (let e = 0; e < 2; e++) {
        const weight = topo.weights[e + 1][i]
        if (weight) {
          pivot.fromArray(base, 3 * n + 6 + 3 * e)
          const q = p.clone().sub(pivot).applyMatrix3(eyes[e]).add(pivot)
          p.lerp(q, weight * k)
        }
      }
      p.applyMatrix3(rot)
      coord.setXYZ(i, p.x + packet[9], -p.y - packet[10], -p.z - packet[11])
    }
    coord.needsUpdate = true
    camera.aspect = w / h
    camera.fov = T.MathUtils.radToDeg(2 * Math.atan(h / (2 * packet[12])))
    camera.updateProjectionMatrix()
    if (renderer.domElement.width !== 2 * w || renderer.domElement.height !== 2 * h)
      renderer.setSize(2 * w, 2 * h)
    renderer.render(scene, camera)
    return renderer.domElement
  }
}

export function alignment(
  state: () => {
    video: HTMLVideoElement
    previous: Packet
    ranges: unknown[]
    baseline?: number
    lens: number
  },
) {
  let active = false,
    frozen = false,
    epoch = 0,
    render: Awaited<ReturnType<typeof projector>>,
    expiry: number,
    controller: AbortController
  const [photo, lines] = $('#frame').querySelectorAll('canvas')
  const button = $('#overlay'),
    freeze = $('#freeze'),
    alpha = $('#alpha')
  const originalStats = $('.stats').textContent
  const label = (text: string) => ($('#status').textContent = text)
  function erase() {
    lines.width = photo.width = 1
    freeze.disabled = true
  }
  function close() {
    epoch++
    controller?.abort()
    clearTimeout(expiry)
    erase()
    active = frozen = false
    freeze.textContent = 'Freeze'
    $('#alignment').hidden = true
    button.setAttribute('aria-pressed', 'false')
    $('#stage').classList.remove('aligning')
    $('.stats').textContent = originalStats
  }
  async function loop(token: number) {
    while (token === epoch && !frozen) {
      await alignFrame(token)
      await new Promise<void>((resolve) => setTimeout(resolve, 35))
    }
  }
  function showLost(frame: HTMLCanvasElement, start: number) {
    clearTimeout(expiry)
    erase()
    if (frame.width && frame.height && performance.now() - start < 1800) {
      photo.width = frame.width
      photo.height = frame.height
      photo.getContext('2d')!.drawImage(frame, 0, 0)
    }
    label('Looking for one face?')
  }
  async function decode(response: Response, baseline?: number) {
    if (!response.ok) throw Error('Face unavailable')
    const packet: Packet = new Float32Array(await response.arrayBuffer())
    if (response.headers.has('X-Aperture')) packet.gap = +response.headers.get('X-Aperture')!
    packet.baseline = baseline
    return packet
  }
  async function alignFrame(token: number) {
    const { video, previous, ranges, baseline, lens } = state()
    const k = +$('#amount').value / 100
    const frame = document.createElement('canvas')
    const scale = Math.min(1, 960 / Math.max(video.videoWidth, video.videoHeight))
    const w = (frame.width = Math.round(video.videoWidth * scale)),
      h = (frame.height = Math.round(video.videoHeight * scale))
    const start = performance.now()
    try {
      frame.getContext('2d')!.drawImage(video, 0, 0, w, h)
      const blob = await new Promise<Blob>((resolve, reject) =>
        frame.toBlob((b) => (b ? resolve(b) : reject(Error('Encoding failed'))), 'image/jpeg', 0.94),
      )
      if (token !== epoch) return
      controller = new AbortController()
      const response = await fetch('/overlay', {
        method: 'POST',
        signal: controller.signal,
        headers: {
          'X-Lens': String(lens),
          'X-Driver': $('#quality').value,
          'X-Ranges': JSON.stringify(ranges),
          'X-Strength': String(k),
        },
        body: new Blob([previous.subarray(0, 17821 * 3), blob]),
      })
      const packet = await decode(response, baseline)
      if (token !== epoch) return
      render ??= await projector()
      if (token !== epoch) return
      if (performance.now() - start > 2200) throw Error('Stale')
      const wire = render(previous, packet, k, w, h)
      photo.width = w
      photo.height = h
      lines.width = wire.width
      lines.height = wire.height
      photo.getContext('2d')!.drawImage(frame, 0, 0)
      lines.getContext('2d')!.drawImage(wire, 0, 0)
      label('Live · Camera overlay')
      freeze.disabled = false
      clearTimeout(expiry)
      expiry = setTimeout(() => {
        erase()
        label('Waiting for tracking…')
      }, 1800)
    } catch {
      if (token !== epoch) return
      clearTimeout(expiry)
      erase()
      if (w && h && performance.now() - start < 1800) {
        photo.width = w
        photo.height = h
        photo.getContext('2d')!.drawImage(frame, 0, 0)
      }
      label('Looking for one face…')
    }
  }
  function open() {
    active = true
    button.setAttribute('aria-pressed', 'true')
    $('#alignment').hidden = false
    $('#stage').classList.add('aligning')
    $('.stats').textContent = 'Mirrored · Estimated lens and pose'
    label('Aligning mesh…')
    loop(++epoch)
  }
  const opacity = (alpha.oninput = () => {
    lines.style.opacity = String(+alpha.value / 100)
    $('#alphaLabel').textContent = alpha.value + '%'
  })
  opacity()
  freeze.onclick = () => {
    frozen = !frozen
    epoch++
    controller?.abort()
    clearTimeout(expiry)
    freeze.textContent = frozen ? 'Resume' : 'Freeze'
    if (frozen) label('Frozen · Camera still on')
    else {
      erase()
      label('Aligning mesh…')
      loop(epoch)
    }
  }
  return {
    open,
    close,
    get active() {
      return active
    },
  }
}
