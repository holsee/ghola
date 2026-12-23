import * as T from '/three.js'

// Use the same transformed vertices, camera, triangle indices and quad edges
// when the browser cannot allocate a WebGL context.
export function makeRenderer() {
  const canvas = document.createElement('canvas')
  try {
    const context = canvas.getContext('webgl2', { alpha: true, antialias: true })
    if (context) return new T.WebGLRenderer({ canvas, context, alpha: true, antialias: true })
  } catch (e) {
    console.warn('Using canvas mesh renderer', e)
  }
  const el = document.createElement('canvas'),
    ctx = el.getContext('2d')!
  el.dataset.renderer = 'software'
  let scale = 1,
    left = 0,
    width = 1
  const v = new T.Vector3(),
    m = new T.Matrix4()
  return {
    domElement: el,
    setPixelRatio() {},
    setScissorTest() {},
    setScissor() {},
    setSize(w: number, h: number) {
      if (!w || !h) return
      scale = Math.min(1.5, 930 / Math.max(w, h))
      el.width = Math.round(w * scale)
      el.height = Math.round(h * scale)
      el.style.width = w + 'px'
      el.style.height = h + 'px'
    },
    setViewport(x: number, y: number, w: number, _h: number) {
      left = Math.round(x * scale)
      width = Math.round((x + w) * scale) - left
    },
    render(scene: T.Scene, camera: T.Camera) {
      const W = width,
        H = el.height
      if (W < 1 || H < 1) return
      const [body, grid] = scene.children[0].children as [
          T.Mesh<T.BufferGeometry, T.Material[]>,
          T.LineSegments<T.BufferGeometry, T.LineBasicMaterial>,
        ],
        geo = body.geometry
      const { position, normal, color } = geo.attributes
      if (!normal) return
      const img = ctx.createImageData(W, H),
        rgba = img.data,
        depth = new Float32Array(W * H).fill(Infinity)
      const n = position.count,
        X = new Float32Array(n),
        Y = X.slice(),
        Z = X.slice(),
        light = X.slice()
      scene.updateMatrixWorld()
      camera.updateMatrixWorld()
      m.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse).multiply(
        body.matrixWorld,
      )
      for (let i = 0; i < n; i++) {
        v.fromBufferAttribute(position, i).applyMatrix4(m)
        X[i] = (v.x + 1) * W * 0.5
        Y[i] = (1 - v.y) * H * 0.5
        Z[i] = v.z
        v.fromBufferAttribute(normal, i).transformDirection(body.matrixWorld)
        light[i] = 0.46 + 0.63 * Math.max(0, v.x * 0.28 + v.y * 0.48 + v.z * 0.83)
      }
      const tri = geo.index!.array,
        cols = color.array,
        alpha = body.material[1].opacity
      for (let k = 0; k < tri.length; k += 3) triangle(k)
      function triangle(k: number) {
        const a = tri[k],
          b = tri[k + 1],
          d = tri[k + 2],
          x = X[a],
          y = Y[a]
        const u = X[b] - x,
          v = X[d] - x,
          s = Y[b] - y,
          t = Y[d] - y,
          det = u * t - v * s
        if (Math.abs(det) < 0.0001) return
        const x0 = Math.max(0, Math.floor(Math.min(x, X[b], X[d]))),
          x1 = Math.min(W - 1, Math.ceil(Math.max(x, X[b], X[d])))
        const y0 = Math.max(0, Math.floor(Math.min(y, Y[b], Y[d]))),
          y1 = Math.min(H - 1, Math.ceil(Math.max(y, Y[b], Y[d])))
        const opacity = k < geo.groups[0].count ? 255 : 255 * alpha
        if (!opacity) return
        for (let j = y0; j <= y1; j++)
          for (let i = x0; i <= x1; i++) {
            const f = ((i - x) * t - (j - y) * v) / det,
              g = ((j - y) * u - (i - x) * s) / det,
              h = 1 - f - g
            if (Math.min(f, g, h) < 0) continue
            const z = Z[a] * h + Z[b] * f + Z[d] * g,
              l = j * W + i
            if (z >= depth[l]) continue
            depth[l] = z
            const q = light[a] * h + light[b] * f + light[d] * g
            for (let channel = 0; channel < 3; channel++)
              rgba[4 * l + channel] =
                255 *
                q *
                Math.sqrt(
                  cols[3 * a + channel] * h + cols[3 * b + channel] * f + cols[3 * d + channel] * g,
                )
            rgba[4 * l + 3] = opacity
          }
      }
      if (grid.visible) wireframe()
      function wireframe() {
        const edges = grid.geometry.index!.array,
          opacity = grid.material.opacity
        for (let k = 0; k < edges.length; k += 2) {
          const a = edges[k],
            b = edges[k + 1],
            dx = X[b] - X[a],
            dy = Y[b] - Y[a],
            steps = Math.max(1, Math.ceil(Math.max(Math.abs(dx), Math.abs(dy))))
          for (let j = 0; j < steps; j++) plot(j / steps)
          function plot(f: number) {
            const i = Math.round(X[a] + dx * f),
              y = Math.round(Y[a] + dy * f)
            if (i < 0 || y < 0 || i >= W || y >= H) return
            const l = y * W + i
            if (Z[a] + (Z[b] - Z[a]) * f > depth[l] + 0.00007) return
            for (let ch = 0; ch < 3; ch++) rgba[4 * l + ch] *= 1 - opacity * 0.8
            rgba[4 * l + 3] = Math.max(rgba[4 * l + 3], 255 * opacity)
          }
        }
      }
      ctx.putImageData(img, left, 0)
    },
  }
}
