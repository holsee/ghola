import { motion } from './core.js'
import type { Packet } from './dom.js'
import type { NormalizedLandmark } from '@mediapipe/tasks-vision'

async function initialize() {
  const path = '/generated/vision_bundle.mjs'
  const { FilesetResolver, FaceLandmarker }: typeof import('@mediapipe/tasks-vision') =
    await import(path)
  const files = await FilesetResolver.forVisionTasks('/generated')
  return FaceLandmarker.createFromOptions(files, {
    baseOptions: { modelAssetPath: '/generated/face.task' },
    outputFaceBlendshapes: true,
    outputFacialTransformationMatrixes: true,
    runningMode: 'IMAGE',
    numFaces: 1,
  })
}

function aperture(points: NormalizedLandmark[], width: number, height: number) {
  const dx = (a: number, b: number) => (points[a].x - points[b].x) * width
  const dy = (a: number, b: number) => (points[a].y - points[b].y) * height
  const x = dx(291, 61),
    y = dy(291, 61)
  const gaps = [
    [14, 13],
    [87, 82],
    [317, 312],
  ].map(([a, b]) => x * dy(a, b) - y * dx(a, b))
  return (
    gaps.sort((a, b) => a - b)[1] /
    Math.max(1, Math.hypot(x, y)) /
    Math.max(1, Math.hypot(dx(33, 263), dy(33, 263)))
  )
}
function adjust(values: number[], ranges: unknown[]) {
  const groups = [[44, 45], [25], [38], [9, 10], [3, 4, 5]]
  groups.forEach((group, i) => {
    const range = ranges[i]
    if (Array.isArray(range)) {
      const [floor, gain] = range
      for (const j of group) values[j] = Math.min(1, Math.max(0, (values[j] - floor) * gain))
    }
  })
}
let detector: ReturnType<typeof initialize> | undefined
export async function fast(
  blob: Blob | HTMLCanvasElement,
  ranges: unknown[],
  baseline?: number,
  stages?: number[],
) {
  const model = await (detector ??= initialize())
  const image = blob instanceof Blob ? await createImageBitmap(blob) : blob
  stages?.push(performance.now())
  try {
    const result = model.detect(image)
    stages?.push(performance.now())
    if (!result.faceLandmarks.length) throw Error('No face')
    const values = result.faceBlendshapes[0].categories.map((c) => c.score)
    adjust(values, ranges)
    const matrix = result.facialTransformationMatrixes[0].data
    const pose = [0, 4, 8, 1, 5, 9, 2, 6, 10].map((i) => matrix[i])
    const packet: Packet = await motion(values, pose)
    packet.gap = aperture(result.faceLandmarks[0], image.width, image.height)
    packet.baseline = baseline
    return packet
  } finally {
    if (image instanceof ImageBitmap) image.close()
  }
}
