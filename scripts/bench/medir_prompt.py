#!/usr/bin/env python3
"""Mide tokens del system prompt y del tool schema de glory-harness (coste $0).

Uso: python3 scripts/bench/medir_prompt.py [--bin RUTA] [--json salida.json]

Arranca un mock LLM local que captura el request real de `glory-harness run`
(con AGENTE_MODO=local para incluir las tools de archivo), y cuenta tokens con
tiktoken o200k_base (mismo tokenizador que jcode.sh):
  - system prompt core (antes de [ENTORNO]) y completo
  - tool schema (JSON de `tools`) y desglose por tool
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

GH = os.environ.get("GH", str(Path.home() / "bin" / "glory-harness" / "glory-harness.exe"))


class Mock(BaseHTTPRequestHandler):
    capturado = {}

    def log_message(self, *args):
        pass

    def do_POST(self):
        largo = int(self.headers.get("Content-Length", "0"))
        Mock.capturado["body"] = json.loads(self.rfile.read(largo) or b"{}")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        self.wfile.write(b'data: {"choices":[{"delta":{"content":"ok"}}]}\n\n')
        self.wfile.write(
            b'data: {"choices":[{"delta":{},"finish_reason":"stop"}],'
            b'"usage":{"prompt_tokens":10,"completion_tokens":2}}\n\n'
        )
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()


def medir(binario):
    import tiktoken

    enc = tiktoken.get_encoding("o200k_base")
    srv = ThreadingHTTPServer(("127.0.0.1", 0), Mock)
    puerto = srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix="medir-prompt-") as tmp:
        (Path(tmp) / "fixture.txt").write_text("hola\n", encoding="utf-8")
        env = dict(os.environ)
        env["GLORY_URL_DEEPSEEK"] = f"http://127.0.0.1:{puerto}/v1/chat/completions"
        env["DEEPSEEK_API"] = "mock-local"
        env["AGENTE_MODO"] = "local"
        r = subprocess.run(
            [binario, "run", "--provider", "deepseek", "--modelo", "deepseek-v4-flash",
             "--dir", tmp, "--prompt", "di ok", "--modo", "autonomo", "--json"],
            env=env, capture_output=True, text=True, timeout=60,
        )
    srv.shutdown()
    if r.returncode != 0:
        raise SystemExit(f"glory-harness run falló ({r.returncode}): {r.stderr.strip()[-400:]}")
    body = Mock.capturado.get("body", {})
    sistemas = [m.get("content", "") for m in body.get("messages", []) if m.get("role") == "system"]
    principal = sistemas[0] if sistemas else ""
    corte = principal.find("[ENTORNO]")
    core = principal[:corte].rstrip() if corte >= 0 else principal
    tools = body.get("tools", [])
    por_tool = []
    for t in tools:
        fn = t.get("function", {})
        por_tool.append({
            "nombre": fn.get("name", ""),
            "tokens": len(enc.encode(json.dumps(t, ensure_ascii=False))),
            "desc_chars": len(fn.get("description", "")),
        })
    por_tool.sort(key=lambda x: -x["tokens"])
    return {
        "system_prompt_core_tokens": len(enc.encode(core)),
        "system_prompt_completo_tokens": len(enc.encode(principal)),
        "system_prompt_chars": len(principal),
        "tool_schema_tokens": len(enc.encode(json.dumps(tools, ensure_ascii=False))),
        "tools": len(tools),
        "por_tool": por_tool,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", default=GH)
    ap.add_argument("--json", default="")
    args = ap.parse_args()
    datos = medir(args.bin)
    texto = json.dumps(datos, ensure_ascii=False, indent=2)
    print(texto)
    if args.json:
        Path(args.json).write_text(texto + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
