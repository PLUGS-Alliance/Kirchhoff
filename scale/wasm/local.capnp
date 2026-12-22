using Workerd = import "/workerd/workerd.capnp";
# The Workers runtime on this machine, for scale/wasm/worker.js. Copy worker.js, piece.wasm and fleet.bin beside this file.
const config :Workerd.Config = (
  services = [(name = "main", worker = (
    modules = [
      (name = "worker.js", esModule = embed "worker.js"),
      (name = "piece.wasm", wasm = embed "piece.wasm")
    ],
    bindings = [(name = "CASE", data = embed "fleet.bin")],
    compatibilityDate = "2026-01-01"
  ))],
  sockets = [(name = "http", address = "127.0.0.1:8791", http = (), service = "main")]
);
