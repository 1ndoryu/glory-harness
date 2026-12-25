#!/usr/bin/env python3
"""bench-v1: bench propio del harness (evaluacion determinista, sin juez LLM).

Cada tarea vive en scripts/bench/tareas/bench-v1/<id>/ con:
  tarea.json  {id, titulo, prompt, evaluar: [checks], solucion: {...}}
  fixture/    archivos copiados a un workspace temporal (el original no se toca)

Uso:
  python3 scripts/bench/bench_v1.py --listar
  python3 scripts/bench/bench_v1.py --bin /ruta/glory-harness --provider sybil \\
      --modelo deepseek-ai/DeepSeek-V4.1-Flash-1214 --razonamiento medium
  python3 scripts/bench/bench_v1.py --falso          # autoprueba del evaluador
  ... --tarea t01-bug-logica --json salida.json --timeout 180
  ... --tarea t01-bug-logica,t05-localizar          # varias tareas (canario-v1)
  # Referencias (cualquier CLI agente): --comando con {prompt} y {dir}
  python3 scripts/bench/bench_v1.py --comando 'opencode run {prompt}'
  python3 scripts/bench/bench_v1.py --comando 'mini-extra swebench ... {dir} {prompt}'

Checks:
  {"tipo": "comando", "cmd": [...]}                      exit 0 en el workspace
  {"tipo": "salida_contiene", "texto": ["a.py:5"]}       la respuesta del harness
  {"tipo": "archivo_contiene", "ruta": "x", "texto": "y"}
  {"tipo": "archivo_no_contiene", "ruta": "x", "texto": "y"}
  {"tipo": "archivo_igual", "ruta": "x"}                 intacto frente al fixture
"""
import argparse
import atexit
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

RAIZ = Path(__file__).resolve().parent
TAREAS = RAIZ / "tareas" / "bench-v1"


def cargar_tareas(solo=""):
    elegidas = {t.strip() for t in solo.split(",") if t.strip()}
    if elegidas:
        desconocidas = elegidas - {c.name for c in TAREAS.iterdir() if (c / "tarea.json").is_file()}
        if desconocidas:
            raise SystemExit(f"bench-v1: tarea(s) desconocida(s): {', '.join(sorted(desconocidas))}")
    tareas = []
    for carpeta in sorted(TAREAS.iterdir()):
        archivo = carpeta / "tarea.json"
        if not archivo.is_file():
            continue
        tarea = json.loads(archivo.read_text(encoding="utf-8"))
        tarea["_carpeta"] = carpeta
        if elegidas and tarea["id"] not in elegidas:
            continue
        tareas.append(tarea)
    return tareas


def bash_de_confianza():
    """bash para los checks: en Windows, el `bash.exe` de System32 es WSL y
    no ve el workspace; Git Bash sí. Fuera de Windows, el del PATH."""
    if os.name != "nt":
        return shutil.which("bash") or "bash"
    candidatos = [shutil.which("bash"), r"C:\Program Files\Git\bin\bash.exe",
                  r"C:\Program Files\Git\usr\bin\bash.exe"]
    for c in candidatos:
        if c and "system32" not in c.lower():
            return c
    return "bash"


ARRASTRE = '''import runpy, sys
ws, modo, resto = sys.argv[1], sys.argv[2], sys.argv[3:]
sys.path.insert(0, ws)
if modo == "-c":
    sys.argv = ["-c"] + resto[1:]
    exec(compile(resto[0], "<string>", "exec"), {"__name__": "__main__"})
elif modo == "-m":
    sys.argv = [resto[0]] + resto[1:]
    runpy.run_module(resto[0], run_name="__main__", alter_sys=True)
else:
    sys.argv = resto
    runpy.run_path(resto[0], run_name="__main__")
'''


def comando_python(cmd, ws):
    """Arrastre para checks python3: mismo interprete del runner y workspace en
    sys.path aunque el Python este aislado (`._pth`: ignora PYTHONPATH y cwd)."""
    if not cmd or cmd[0] != "python3":
        return cmd
    if shutil.which("python3") is None:
        cmd[0] = sys.executable
    arrastre = Path(tempfile.gettempdir()) / f"bench-v1-arrastre-{os.getpid()}.py"
    if not arrastre.is_file():
        arrastre.write_text(ARRASTRE, encoding="utf-8")
        atexit.register(lambda: arrastre.unlink(missing_ok=True))
    resto = cmd[1:]
    if resto and resto[0] in ("-c", "-m"):
        modo, resto = resto[0], resto[1:]
    else:
        modo = "path"
    return [cmd[0], str(arrastre), str(ws), modo] + resto


def _menciona_linea(texto, exigido):
    """`archivo:linea` también vale como "archivo, línea N" (el modelo lo escribe así)."""
    if ":" not in exigido:
        return exigido in texto
    archivo, linea = exigido.rsplit(":", 1)
    if not linea.isdigit():
        return exigido in texto
    delante = re.search(re.escape(archivo) + r"[^\n\d]{0,16}" + linea + r"\b", texto)
    detras = re.search(r"\b" + linea + r"[^\n]{0,16}" + re.escape(archivo), texto)
    return bool(delante or detras)


def correr(cmd, **kw):
    """Subprocess con salida UTF-8 tolerante: en Windows cp1252 rompe con tildes."""
    return subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8",
                          errors="replace", **kw)


def evaluar_check(check, ws, fixture, salida):
    tipo = check["tipo"]
    if tipo == "comando":
        cmd = comando_python(list(check["cmd"]), ws)
        if cmd and cmd[0] == "bash":
            cmd[0] = bash_de_confianza()
        # El workspace en PYTHONPATH: `-c` y `-m` importan los módulos del
        # fixture en cualquier instalación de Python (algunas arrancan sin cwd).
        env = dict(os.environ)
        env["PYTHONPATH"] = str(ws) + os.pathsep + env.get("PYTHONPATH", "")
        r = correr(cmd, cwd=ws, timeout=120, env=env)
        detalle = (r.stdout + r.stderr).strip()[-200:]
        return r.returncode == 0, ("" if r.returncode == 0 else detalle)
    if tipo == "salida_contiene":
        faltan = [t for t in check["texto"] if not _menciona_linea(salida, t)]
        return not faltan, ("" if not faltan else f"falta en la salida: {faltan}")
    if tipo == "archivo_contiene":
        ruta = Path(ws) / check["ruta"]
        ok = ruta.is_file() and check["texto"] in ruta.read_text(encoding="utf-8", errors="replace")
        return ok, ("" if ok else f"{check['ruta']} no contiene {check['texto']!r}")
    if tipo == "archivo_no_contiene":
        ruta = Path(ws) / check["ruta"]
        ok = ruta.is_file() and check["texto"] not in ruta.read_text(encoding="utf-8", errors="replace")
        return ok, ("" if ok else f"{check['ruta']} aun contiene {check['texto']!r}")
    if tipo == "archivo_igual":
        ruta = Path(ws) / check["ruta"]
        actual = ruta.read_bytes() if ruta.is_file() else None
        esperado = (Path(fixture) / check["ruta"]).read_bytes()
        return actual == esperado, ("" if actual == esperado else f"{check['ruta']} fue modificado")
    return False, f"check desconocido: {tipo}"


def correr_harness(args, tarea, ws):
    if args.comando:
        # Referencia externa: plantilla con {prompt} y {dir}; sin uso de tokens.
        cmd = [
            parte.replace("{prompt}", tarea["prompt"]).replace("{dir}", str(ws))
            for parte in shlex.split(args.comando)
        ]
    else:
        cmd = shlex.split(args.bin) + [
            "run", "--provider", args.provider, "--modelo", args.modelo,
            "--dir", str(ws), "--prompt", tarea["prompt"], "--json",
        ]
        if args.razonamiento:
            cmd += ["--razonamiento", args.razonamiento]
    inicio = time.monotonic()
    try:
        # Las referencias trabajan sobre el directorio actual: el workspace de la tarea.
        r = correr(cmd, timeout=args.timeout, cwd=ws if args.comando else None)
    except subprocess.TimeoutExpired:
        return {"texto": "", "tools": [], "ok": False, "uso": {}, "error": f"timeout {args.timeout}s"}, time.monotonic() - inicio
    dt = time.monotonic() - inicio
    if args.comando:
        # La referencia no habla nuestro --json: stdout entero es la respuesta.
        return {"texto": r.stdout, "tools": [], "ok": r.returncode == 0, "uso": {},
                "error": ("" if r.returncode == 0 else (r.stderr or "").strip()[-300:])}, dt
    try:
        return json.loads(r.stdout), dt
    except ValueError:
        return {"texto": r.stdout.strip(), "tools": [], "ok": r.returncode == 0, "uso": {},
                "error": (r.stderr or "").strip()[-300:]}, dt


def aplicar_solucion(tarea, ws):
    sol = tarea.get("solucion", {})
    for ruta, contenido in sol.get("archivos", {}).items():
        destino = Path(ws) / ruta
        destino.parent.mkdir(parents=True, exist_ok=True)
        destino.write_text(contenido, encoding="utf-8")
    return sol.get("salida", "")


def correr_tarea(args, tarea):
    ws = Path(tempfile.mkdtemp(prefix=f"bench-v1-{tarea['id']}-"))
    fixture = tarea["_carpeta"] / "fixture"
    shutil.copytree(fixture, ws, dirs_exist_ok=True)
    try:
        if args.falso:
            datos, dt = {"texto": aplicar_solucion(tarea, ws), "tools": [], "ok": True, "uso": {}}, 0.0
        else:
            datos, dt = correr_harness(args, tarea, ws)
        checks = [evaluar_check(c, ws, fixture, datos.get("texto", "")) for c in tarea["evaluar"]]
    finally:
        shutil.rmtree(ws, ignore_errors=True)
    uso = datos.get("uso") or {}
    return {
        "id": tarea["id"],
        "paso": all(ok for ok, _ in checks),
        "tiempo_s": round(dt, 2),
        "tokens_prompt": uso.get("tokens_prompt", 0),
        "tokens_complecion": uso.get("tokens_complecion", 0),
        "llamadas": uso.get("llamadas", 0),
        "tools": len(datos.get("tools") or []),
        "fallos": [d for ok, d in checks if not ok],
        "error": datos.get("error", ""),
        # Respuesta recortada para diagnosticar fallos sin volver a correr la tarea.
        "respuesta": (datos.get("texto") or "").strip()[:600],
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", default="glory-harness")
    ap.add_argument("--provider", default="sybil")
    ap.add_argument("--modelo", default="deepseek-ai/DeepSeek-V4.1-Flash-1214")
    ap.add_argument("--razonamiento", default="medium")
    ap.add_argument("--tarea", default="", help="id o lista separada por comas (canario-v1: t01-bug-logica,t05-localizar,t06-recuperar-tool,t07-restringir)")
    ap.add_argument("--comando", default="", help="plantilla de una referencia externa con {prompt} y {dir}")
    ap.add_argument("--timeout", type=int, default=180)
    ap.add_argument("--json", default="")
    ap.add_argument("--listar", action="store_true")
    ap.add_argument("--falso", action="store_true", help="autoprueba: aplica la solucion de cada tarea sin llamar al harness")
    args = ap.parse_args()
    tareas = cargar_tareas(args.tarea)
    if args.listar:
        for t in tareas:
            print(f"{t['id']}: {t['titulo']}")
        return 0
    if not tareas:
        print("bench-v1: no hay tareas", file=sys.stderr)
        return 2
    resultados = []
    for t in tareas:
        fila = correr_tarea(args, t)
        resultados.append(fila)
        estado = "PASA" if fila["paso"] else "FALLA"
        extra = f" | {'; '.join(fila['fallos'])}" if fila["fallos"] else ""
        if fila["error"]:
            extra += f" | error: {fila['error']}"
        print(f"{estado} {fila['id']}: {fila['tiempo_s']}s, {fila['tokens_prompt']}+{fila['tokens_complecion']} tok, "
              f"{fila['llamadas']} llam., {fila['tools']} tools{extra}")
    pasan = sum(1 for r in resultados if r["paso"])
    total = {
        "bench": "bench-v1", "proveedor": args.provider, "modelo": args.modelo,
        "pasan": pasan, "total": len(resultados), "tareas": resultados,
    }
    print(f"bench-v1: {pasan}/{len(resultados)} tareas resueltas, "
          f"{sum(r['tokens_prompt'] for r in resultados)} prompt + "
          f"{sum(r['tokens_complecion'] for r in resultados)} completion tokens, "
          f"{sum(r['llamadas'] for r in resultados)} llamadas")
    if args.json:
        Path(args.json).write_text(json.dumps(total, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0 if pasan == len(resultados) else 1


if __name__ == "__main__":
    sys.exit(main())
