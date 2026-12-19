"""A small MCP client, for the example and the tests. It speaks to the server as an agent's host does."""

import json
import subprocess


class Refused(Exception):
    """The server said no. The text says which rule."""


class Server:
    def __init__(self, binary, log):
        self.process = subprocess.Popen(
            [str(binary), str(log)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8"
        )
        self.number = 0
        self.about = self.ask("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "tests", "version": "0"},
        })
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def ask(self, method, params):
        self.number += 1
        try:
            self.send({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params})
        except BrokenPipeError:
            pass  # It has stopped already, and the next lines say so.
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError(f"the server stopped with status {self.process.wait()}")
        answer = json.loads(line)
        assert answer["id"] == self.number, answer
        if "error" in answer:
            raise RuntimeError(answer["error"]["message"])
        return answer["result"]

    def call(self, tool, /, **args):
        result = self.ask("tools/call", {"name": tool, "arguments": args})
        text = result["content"][0]["text"]
        if result["isError"]:
            raise Refused(text)
        return text

    def close(self):
        self.process.stdin.close()
        return self.process.wait(timeout=10)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()
