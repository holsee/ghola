import type { Packet } from './dom.js'
import { makeRenderer } from './renderer.js'
import * as T from '/three.js'

import { makeContact } from './contact.js'
export async function createViewer(root: HTMLElement, pilot = false) {
  const scope = root.getRootNode() as Document | ShadowRoot
  const control = (id: string) => scope.querySelector<HTMLInputElement>(id)!
  const topo = await (await fetch('/topology.json')).json()
  const count = topo.colors.length,
    size = count * 3
  const contact = makeContact(await (await fetch('/next/contact.json')).json(), count)
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(40, 1, 0.01, 4)
  camera.position.set(0, 0.067, 0.62)
  const renderer = makeRenderer()
  renderer.setPixelRatio(Math.min(2, Math.max(1.5, devicePixelRatio)))
  root.append(renderer.domElement)
  const geometry = new T.BufferGeometry(),
    coord = new T.BufferAttribute(new Float32Array(size), 3)
  geometry.setAttribute('position', coord)
  // Keep the eyes, teeth, gums and tongue solid. Both materials share the
  // animated positions and normals, including in the two comparison views.
  const solid: number[] = [],
    skin: number[] = []
  for (let i = 0; i < topo.tri.length; i += 3) {
    const a = topo.tri[i],
      b = topo.tri[i + 1],
      c = topo.tri[i + 2]
    const inside = [a, b, c].every((index) => topo.colors[index] >= 8)
    ;(inside ? solid : skin).push(a, b, c)
  }
  geometry.setIndex(solid.concat(skin))
  geometry.addGroup(0, solid.length, 0)
  geometry.addGroup(solid.length, skin.length, 1)
  const palette: Record<number, number> = {
    7: 0x081e38,
    8: 0x4d2845,
    9: 0x54344a,
    10: 0xfafafa,
    13: 0xf9ffff,
    20: 0x17425e,
    21: 0x030e22,
  }
  const colors = new Float32Array(size)
  topo.colors.forEach((id: number, i: number) => {
    const c = new T.Color(palette[id] ?? 0x40beed)
    c.multiplyScalar(
      id === 10 ? 0.69 + 0.25 * topo.ao[i] : 0.035 + 0.965 * Math.pow(topo.ao[i], 1.8),
    ).toArray(colors, 3 * i)
  })
  geometry.setAttribute('color', new T.BufferAttribute(colors, 3))
  const material = new T.MeshPhongMaterial({
    vertexColors: true,
    side: T.DoubleSide,
    shininess: 40,
    specular: 0x172a34,
    polygonOffset: true,
    polygonOffsetUnits: 1,
    polygonOffsetFactor: 1,
  })
  const outer = material.clone()
  const surface = new T.Mesh(geometry, [material, outer])
  const edge = new T.BufferGeometry()
  edge.setAttribute('position', coord)
  edge.setIndex(topo.edge)
  const grid = new T.LineSegments(
    edge,
    new T.LineBasicMaterial({
      color: 0x032a54,
      transparent: true,
      opacity: 0.56,
      depthWrite: false,
    }),
  )
  const group = new T.Group()
  scene.add(group)
  const shell = new T.BufferGeometry()
  shell.setIndex(topo.cornea)
  shell.setAttribute('position', coord)
  const glints = new T.Mesh(
    shell,
    new T.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      vertexShader: `varying vec3 N;
      void main(){N=normalMatrix*normal;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
      fragmentShader: `varying vec3 N;
      void main(){
        vec3 n=normalize(N);
        float a=pow(max(0.,dot(n,normalize(vec3(.16,.13,1.)))),440.);
        float b=pow(max(0.,dot(n,normalize(vec3(-.25,.1,1.)))),220.);
        gl_FragColor=vec4(.92,.99,1.,.94*a+.34*b);
      }`,
    }),
  )
  glints.frustumCulled = false
  group.add(surface, grid, glints)
  scene.add(new T.HemisphereLight(0xcde9ff, 0x8aaacc, 0.93))
  function sun(x: number, y: number, z: number, color: number, power: number) {
    const light = new T.DirectionalLight(color, power)
    light.position.set(x, y, z)
    scene.add(light)
  }
  sun(3, 4, 4, 0xfffaff, 2.05)
  sun(-4, 1, -3, 0xa6ecff, 2.6)
  sun(1, 0, -3, 0xeaffff, 2)
  sun(-1, -3, 4, 0xd8eeff, 0.55)
  let zoom = 1,
    yaw = 0,
    pitch = 0,
    base: Packet,
    joints: T.Vector3[],
    rest: Packet,
    current: Packet,
    target: Packet,
    strength = 1,
    dirty = true,
    pair: Packet[] | null
  const angle = control('#angle')
  function orient(y: number, p = pitch) {
    yaw = T.MathUtils.euclideanModulo(y + 180, 360) - 180
    if (y === 180) yaw = 180
    pitch = T.MathUtils.clamp(p, -75, 75)
    group.rotation.set((pitch * Math.PI) / 180, (yaw * Math.PI) / 180, 0, 'YXZ')
    angle.value = String(Math.round(yaw))
    control('#degrees').value = Math.round(yaw) + '°'
    dirty = true
  }
  function resize() {
    const w = root.clientWidth,
      h = root.clientHeight,
      aspect = w / h / (pair ? 2 : 1)
    const margin = pilot
      ? h * 0.1
      : innerWidth <= 740
        ? 124
        : Math.min(210, Math.max(164, h * 0.235))
    const height =
      Math.max((0.34 * h) / Math.max(1, h - margin - (pair ? 75 : 0)), 0.29 / aspect) / zoom
    const cy = zoom > 1 ? 0.055 * (1 - 1 / zoom) : 0
    // Portrait perspective, off-axis to frame the bust without tilting the face.
    camera.fov = T.MathUtils.radToDeg(2 * Math.atan(height / (2 * 0.55)))
    camera.aspect = aspect
    camera.setViewOffset(aspect, 1, 0, (0.067 - cy) / height, aspect, 1)
    camera.updateProjectionMatrix()
    if (w && h) renderer.setSize(w, h)
    dirty = true
  }
  renderer.domElement.addEventListener('webglcontextrestored', resize)
  new ResizeObserver(resize).observe(root)
  angle.oninput = () => orient(+angle.value)
  let prev: PointerEvent | null
  root.onpointerdown = (e) => {
    root.setPointerCapture(e.pointerId)
    prev = e
  }
  root.onpointermove = (e) => {
    if (!prev) return
    orient(yaw + (e.clientX - prev.clientX) * 0.38, pitch + (e.clientY - prev.clientY) * 0.32)
    prev = e
  }
  root.onlostpointercapture = () => (prev = null)
  function magnify(k: number) {
    zoom = T.MathUtils.clamp(zoom * k, 0.65, 3.5)
    resize()
  }
  root.onwheel = (e) => {
    e.preventDefault()
    magnify(Math.exp(-e.deltaY * 0.001))
  }
  control('#in').onclick = () => magnify(1.2)
  control('#out').onclick = () => magnify(1 / 1.2)
  control('#reset').onclick = root.ondblclick = () => {
    zoom = 1
    orient(0, 0)
    resize()
  }
  control('#wire').onclick = (e) => {
    grid.visible = !grid.visible
    const label = control('#wire').querySelector('span') || control('#wire')
    label.textContent = grid.visible ? 'Wireframe on' : 'Wireframe off'
    control('#wire').setAttribute('aria-pressed', String(grid.visible))
    dirty = true
  }
  const toggle = control('#transparent')
  const panel = control('#opacityPanel')
  const slider = control('#opacity')
  function transparency() {
    const fade = panel.hidden ? 0 : Number(slider.value) / 100
    outer.opacity = 1 - fade
    outer.transparent = fade > 0
    outer.side = fade > 0 ? T.FrontSide : T.DoubleSide
    outer.needsUpdate = true
    grid.material.opacity = 0.56 * (1 - 0.75 * fade)
    grid.renderOrder = fade > 0 ? 1 : 0
    control('#opacityValue').value = slider.value + '%'
    dirty = true
  }
  toggle.onclick = () => {
    panel.hidden = !panel.hidden
    toggle.setAttribute('aria-pressed', String(!panel.hidden))
    transparency()
  }
  slider.oninput = transparency

  // Linear blend skinning about fitted joint centres. The eye transforms
  // are relative to the head. Neck weight leaves the shoulders anchored.
  const p = new T.Vector3(),
    rotated = new T.Vector3(),
    eye = new T.Vector3()
  const matrices = [0, 1, 2].map(() => new T.Matrix3())
  const unit = new T.Quaternion(),
    q = new T.Quaternion(),
    rotation = new T.Matrix4()
  function deform() {
    contact.update(base, current, target, strength)
    const [neck, left, right] = topo.weights
    const [head, L, R] = matrices
    matrices.forEach((m, i) => {
      m.fromArray(current, 9 * i).transpose()
      q.setFromRotationMatrix(rotation.setFromMatrix3(m))
        .normalize()
        .slerp(unit, 1 - strength)
      m.setFromMatrix4(rotation.makeRotationFromQuaternion(q))
    })
    for (let i = 0; i < count; i++) {
      const j = i * 3
      p.fromArray(base, j)
      p.x += strength * current[27 + j]
      p.y += strength * current[28 + j] + contact.y[i]
      p.z += strength * current[29 + j] + contact.z[i]
      if (left[i] || right[i]) {
        const pivot = joints[left[i] ? 2 : 3]
        eye
          .copy(p)
          .sub(pivot)
          .applyMatrix3(left[i] ? L : R)
          .add(pivot)
        p.lerp(eye, left[i] + right[i])
      }
      rotated.copy(p).sub(joints[1]).applyMatrix3(head).add(joints[1])
      p.lerp(rotated, 1 - neck[i])
      coord.setXYZ(i, p.x, p.y - 0.236, p.z - 0.03)
    }
    coord.needsUpdate = true
    geometry.computeVertexNormals()
    shell.computeVertexNormals()
    dirty = true
  }
  surface.frustumCulled = grid.frustumCulled = false
  function closeLips(frame?: Packet | null) {
    // Bring the lower face and teeth through abrupt closures together.
    if ((frame?.gap ?? Infinity) < 0.014) {
      for (let i = 0; i < count; i++) {
        const a = 0.9 * T.MathUtils.clamp((0.272 - base[3 * i + 1]) / 0.025, 0, 1)
        for (let j = 27 + i * 3; j < 30 + i * 3; j++) current[j] += a * (target[j] - current[j])
      }
    }
  }
  let steps = 0,
    smoothing = 0.4
  function draw() {
    if (steps > 0) {
      const alpha = steps === 1 ? 1 : smoothing
      for (let i = 0; i < current.length; i++) current[i] += (target[i] - current[i]) * alpha
      steps--
      deform()
    }
    if (dirty) {
      const w = root.clientWidth,
        h = root.clientHeight
      if (pair) {
        renderer.setScissorTest(true)
        pair.forEach((data, i) => {
          for (let j = 0; j < size; j += 3)
            coord.setXYZ(j / 3, data[j], data[j + 1] - 0.236, data[j + 2] - 0.03)
          coord.needsUpdate = true
          geometry.computeVertexNormals()
          shell.computeVertexNormals()
          renderer.setViewport((i * w) / 2, 0, w / 2, h)
          renderer.setScissor((i * w) / 2, 0, w / 2, h)
          renderer.render(scene, camera)
        })
        renderer.setScissorTest(false)
      } else {
        renderer.setViewport(0, 0, w, h)
        renderer.render(scene, camera)
      }
      dirty = false
    }
    requestAnimationFrame(draw)
  }
  draw()
  return {
    compare(values: Packet[] | null) {
      steps = 0
      pair = values
      if (!pair) deform()
      zoom = 1
      resize()
    },
    set(data: Packet) {
      base = data.slice(0, size)
      joints = [0, 1, 2, 3].map((i) => new T.Vector3().fromArray(data, size + 3 * i))
      target = rest = data.slice(size + 12)
      current = rest.slice()
      steps = 0
      deform()
    },
    sample(frame: Packet) {
      target = frame
      current.set(frame)
      steps = 0
      deform()
    },
    pose(frame?: Packet | null, slow = false) {
      if (!current) return
      target = frame ?? rest
      closeLips(frame)
      smoothing = slow ? 0.14 : 0.4
      steps = slow ? 30 : 10
    },
    amount(k: number) {
      strength = k
      if (base) deform()
    },
  }
}
