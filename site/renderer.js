// The page coalesces pointer events while the worker replays a stroke.
const encoder = new TextEncoder()
const decoder = new TextDecoder()
const engine = WebAssembly.instantiateStreaming(fetch('studio.wasm'))
let wet = false

async function landscape() {
  const bitmap = await createImageBitmap(await (await fetch('eyrie.webp')).blob())
  const ctx = new OffscreenCanvas(800, 470).getContext('2d')
  ctx.drawImage(bitmap, 0, 0, 800, 470)
  bitmap.close()
  return ctx.getImageData(0, 0, 800, 470).data
}

onmessage = async ({ data }) => {
  try {
    const { instance } = await engine
    const { input, memory, paint, output, set_ground } = instance.exports
    function write(bytes) {
      const start = input(bytes.length)
      new Uint8Array(memory.buffer, start, bytes.length).set(bytes)
    }
    if (wet !== data.wet) {
      write(data.wet ? await landscape() : new Uint8Array())
      set_ground()
      wet = data.wet
    }
    write(encoder.encode(data.source))
    const count = paint(data.through)
    const start = output()
    if (count < 0) {
      postMessage({ error: decoder.decode(new Uint8Array(memory.buffer, start, -count)) })
      return
    }
    const image = memory.buffer.slice(start, start + 800 * 470 * 4)
    postMessage({ image, count }, [image])
  } catch (error) {
    postMessage({ error: error.message })
  }
}
