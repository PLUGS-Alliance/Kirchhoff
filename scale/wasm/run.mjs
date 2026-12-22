// Runs feeders of a case as WebAssembly under Node: `node run.mjs WASM CASE SECONDS THREADS FEEDERS`.
import { readFileSync } from 'node:fs'
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads'

function piece(wasm, bytes, feeder, seconds) {
  const { exports: x } = new WebAssembly.Instance(wasm, {})
  const words = bytes.length / 8
  const at = x.room(words)
  new Uint8Array(x.memory.buffer).set(bytes, at)
  const began = performance.now()
  const out = x.run(at, words, feeder, seconds)
  const ms = performance.now() - began
  const said = [...new BigInt64Array(x.memory.buffer, out, 7)]
  return { feeder, ms, memory: x.memory.buffer.byteLength, digest: BigInt.asUintN(64, said[0]).toString(16).padStart(16, '0') }
}

if (isMainThread) {
  const [path, file, seconds, threads, feeders] = process.argv.slice(2)
  const wasm = new WebAssembly.Module(readFileSync(path))
  const bytes = new Uint8Array(readFileSync(file))
  const began = performance.now()
  const jobs = Array.from({ length: +threads }, (_, w) => new Promise((done, fail) => {
    const t = new Worker(new URL(import.meta.url), { workerData: { wasm, bytes, seconds: +seconds, w, threads: +threads, feeders: +feeders } })
    t.on('message', done)
    t.on('error', fail)
  }))
  const all = (await Promise.all(jobs)).flat().sort((a, b) => a.feeder - b.feeder)
  const ms = performance.now() - began
  for (const p of all) console.log(`feeder ${p.feeder} ${p.digest} ms ${p.ms.toFixed(0)} memory ${p.memory}`)
  console.log(`wasm threads ${threads} seconds ${seconds} ms ${ms.toFixed(0)} feeders ${feeders}`)
} else {
  const { wasm, bytes, seconds, w, threads, feeders } = workerData
  const out = []
  for (let f = w; f < feeders; f += threads) out.push(piece(wasm, bytes, f, seconds))
  parentPort.postMessage(out)
}
