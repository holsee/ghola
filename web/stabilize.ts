import { Matrix3, Matrix4, Quaternion, MathUtils } from '/three.js'

// Suppress very small changes in the root rotation only. Keep speech,
// eyelids and gaze on the original frame, even during a quiet interval.
export function stabilize() {
  const rotation = new Matrix3(),
    transform = new Matrix4()
  const previous = new Quaternion(),
    measurement = new Quaternion()
  let last = -Infinity
  return (packet: Float32Array, time: number) => {
    rotation.fromArray(packet).transpose()
    measurement.setFromRotationMatrix(transform.setFromMatrix3(rotation)).normalize()
    const dt = time - last
    last = time
    if (dt <= 0 || dt > 0.25) {
      previous.copy(measurement)
      return
    }
    const angle = MathUtils.radToDeg(previous.angleTo(measurement))
    const release = MathUtils.smoothstep(angle, 0.35, 1.2)
    previous.slerp(measurement, 1 - (1 - release) * Math.exp(-dt / 0.12))
    rotation
      .setFromMatrix4(transform.makeRotationFromQuaternion(previous))
      .transpose()
      .toArray(packet)
  }
}

export function stabilizeClip(motion: Float32Array, size: number) {
  const update = stabilize()
  for (let i = 0; i < 241; i++) update(motion.subarray(size * i, size * i + 9), i / 24)
}
