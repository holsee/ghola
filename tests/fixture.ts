function mockDevice() {
  window.fixture = 'deny'
  window.calls = 0
  navigator.mediaDevices.getUserMedia = async () => {
    window.calls++
    if (window.fixture === 'deny') throw Error('denied')
    const canvas = document.createElement('canvas')
    canvas.width = 384
    canvas.height = 480
    const ctx = canvas.getContext('2d')!
    const pics = await Promise.all(
      [...Array(12).keys(), '13_0', '0_-34'].map(async (i) => {
        const img = new Image()
        img.src = '/fixture/' + i + '.jpg'
        await img.decode()
        return img
      }),
    )
    const stream = (window.mock = canvas.captureStream(20))
    const timer = setInterval(() => {
      if (!stream.active) clearInterval(timer)
      ctx.fillRect(0, 0, 384, 480)
      if (window.fixture === 'blank') return
      const index =
        typeof window.fixture === 'number'
          ? window.fixture
          : Math.min(11, document.querySelector('progress')!.value)
      ctx.drawImage(pics[index], 0, 0)
    }, 45)
    return stream
  }
}
mockDevice()
