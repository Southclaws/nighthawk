// Keep a single render in flight. The main thread coalesces subsequent points.
const encoder = new TextEncoder()
const engine = WebAssembly.instantiateStreaming(fetch('studio.wasm'))

onmessage = async ({ data: { source, through } }) => {
  try {
    const { instance } = await engine
    const { input, memory, paint } = instance.exports
    const bytes = encoder.encode(source)
    const start = input(bytes.length)
    new Uint8Array(memory.buffer, start, bytes.length).set(bytes)
    const result = paint(through)
    if (!result) throw new Error('This stroke is too complex. Try a shorter mark.')
    const image = memory.buffer.slice(result, result + 800 * 470 * 4)
    postMessage({ image }, [image])
  } catch (error) {
    postMessage({ error: error.message })
  }
}
