// The piece as a Worker. `GET /?feeder=3&seconds=3600` runs one feeder of the case bound as CASE.
import wasm from './piece.wasm'

export default {
  async fetch(request, env) {
    const ask = new URL(request.url).searchParams
    const { exports: x } = await WebAssembly.instantiate(wasm, {})
    const bytes = new Uint8Array(env.CASE)
    const at = x.room(bytes.length / 8)
    new Uint8Array(x.memory.buffer).set(bytes, at)
    const out = x.run(at, bytes.length / 8, Number(ask.get('feeder')), Number(ask.get('seconds')))
    const said = [...new BigInt64Array(x.memory.buffer, out, 7)]
    const digest = BigInt.asUintN(64, said[0]).toString(16).padStart(16, '0')
    return new Response(`feeder ${ask.get('feeder')} ${digest} memory ${x.memory.buffer.byteLength}\n`)
  }
}
