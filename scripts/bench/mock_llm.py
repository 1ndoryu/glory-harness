#!/usr/bin/env python3
"""Mock LLM local (OpenAI-compatible SSE) para medir el harness a coste $0.

Uso: python3 scripts/bench/mock_llm.py [--puerto 18080] [--modo simple|tools] [--tools 10]

- simple: responde texto "ok".
- tools: emite `--tools` llamadas encadenadas a `file_read` (fixture.txt) y luego texto.
"""
import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MODO = "simple"
TOOLS = 0


class Manejador(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        largo = int(self.headers.get("Content-Length", "0"))
        cuerpo = json.loads(self.rfile.read(largo) or b"{}")
        mensajes = cuerpo.get("messages", [])
        hechas = sum(1 for m in mensajes if m.get("role") == "tool")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        if MODO == "tools" and hechas < TOOLS:
            self._tool_call(hechas)
        else:
            self._texto("ok")

    def _enviar(self, evento):
        self.wfile.write(f"data: {json.dumps(evento)}\n\n".encode())
        self.wfile.flush()

    def _texto(self, texto):
        self._enviar({"choices": [{"delta": {"content": texto}}]})
        self._enviar(
            {
                "choices": [{"delta": {}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 2},
            }
        )
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()

    def _tool_call(self, n):
        args = json.dumps({"ruta": "fixture.txt"})
        self._enviar(
            {
                "choices": [
                    {
                        "delta": {
                            "tool_calls": [
                                {
                                    "index": 0,
                                    "id": f"call_{n + 1}",
                                    "type": "function",
                                    "function": {"name": "file_read", "arguments": args},
                                }
                            ]
                        }
                    }
                ]
            }
        )
        self._enviar(
            {
                "choices": [{"delta": {}, "finish_reason": "tool_calls"}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 2},
            }
        )
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()


def main():
    global MODO, TOOLS
    ap = argparse.ArgumentParser()
    ap.add_argument("--puerto", type=int, default=18080)
    ap.add_argument("--modo", default="simple")
    ap.add_argument("--tools", type=int, default=0)
    args = ap.parse_args()
    MODO = args.modo
    TOOLS = args.tools
    servidor = ThreadingHTTPServer(("127.0.0.1", args.puerto), Manejador)
    print(f"mock_llm escuchando en 127.0.0.1:{args.puerto} modo={MODO}", flush=True)
    servidor.serve_forever()


if __name__ == "__main__":
    main()
