import type { Packet } from './dom.js' // Distances are expressed in model metres. Apply to the smoothed expression
// on this particular neutral shape, before any head rotation or camera zoom.
export function makeContact(
  map: { pairs: number[][]; ids: number[]; anchors: number[]; weight: number[] },
  count: number,
) {
  const { pairs, ids, anchors, weight } = map
  const y = new Float32Array(count),
    z = new Float32Array(count)
  const dy = new Float32Array(pairs.length * 2),
    dz = dy.slice()
  let previous: Packet | undefined
  function smoothedOpening(target: Packet) {
    const floor = Math.min(0.012, Math.max(0.004, (target.baseline ?? 0.003) + 0.003))
    const raw = Math.max(0, target.gap! - floor)
    // Reduce jitter around contact, without averaging away a speech closure.
    if (previous !== target) {
      const last = previous?.opening ?? raw
      target.opening = raw === 0 ? 0 : Math.abs(last - raw) > 0.01 ? raw : 0.8 * raw + 0.2 * last
      previous = target
    }
    return target.opening!
  }
  function update(base: Packet, current: Packet, target: Packet, strength: number) {
    y.fill(0)
    z.fill(0)
    if (!Number.isFinite(target?.gap)) {
      previous = undefined
      return
    }
    const opening = smoothedOpening(target)
    if (opening >= 0.085) return
    const mix = strength * Math.min(1, (0.085 - opening) / 0.05)
    const seal = Math.max(0, 1 - opening / 0.024)
    function axis(i: number, k: number) {
      return base[3 * i + k] + strength * current[27 + 3 * i + k]
    }
    for (let j = 0; j < pairs.length; j++) {
      const [a, b, taper] = pairs[j]
      const gap = axis(a, 1) - axis(b, 1)
      const wanted = (0.098 * opening - 0.00042) * taper
      const move = (wanted - gap) * mix * 0.5
      const depth = (axis(b, 2) - axis(a, 2)) * mix * seal * 0.45
      dy[2 * j] = move
      dy[2 * j + 1] = -move
      dz[2 * j] = depth
      dz[2 * j + 1] = -depth
    }
    for (let k = 0; k < ids.length; k++) {
      y[ids[k]] += weight[k] * dy[anchors[k]]
      z[ids[k]] += weight[k] * dz[anchors[k]]
    }
  }
  return { update, y, z }
}
