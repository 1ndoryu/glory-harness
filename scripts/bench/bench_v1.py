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
  # Referencias versionadas (plantilla, entorno y tokens incluidos)
  python3 scripts/bench/bench_v1.py --ref opencode --modelo deepseek-ai/DeepSeek-V4.1-Flash-1214
  python3 scripts/bench/bench_v1.py --ref mini --modelo zai-org/GLM-5.3-Flash
  # Referencias ad hoc: --comando con {prompt} y {dir}
  python3 scripts/bench/bench_v1.py --comando 'opencode run {prompt}'
  python3 scripts/bench/bench_v1.py --comando 'otro-cli ... {dir} {prompt}'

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
ENV_USUARIO = Path.home() / ".glory-harness.env"
# opencode fijado del bench (1.19.6): la instalación global 1.19.4 tiene la DB
# corrupta. Se instala con: npm install --prefix C:/tmp/oc-latest opencode-ai@1.19.6
OPENCODE_BIN = os.environ.get("OPENCODE_BIN") or "C:/tmp/oc-latest/node_modules/opencode-ai/bin/opencode.exe"

# Referencias fijadas (bitacora bucle-cli-2026-12-24.md). Cada adaptador define
# el comando (con {prompt}, {dir}, {modelo}), el entorno (las claves entre
# llaves salen de os.environ o de ~/.glory-harness.env) y el archivo donde su
# CLI deja el uso de tokens. Toda referencia bloqueada se anota aqui.
REFERENCIAS = {
    "mini": {
        "programa": [sys.executable, str(RAIZ / "adaptadores" / "mini_run.py"),
                     "-m", "openai/{modelo}", "-t", "{prompt}", "-y",
                     "-o", "{dir}/.mini.traj.json",
                     "-c", "mini.yaml", "-c", "model.context_window=128000"],
        "entorno": {"MSWEA_CONFIGURED": "1", "MSWEA_COST_TRACKING": "ignore_errors",
                    "OPENAI_API_BASE": "https://api.hub.sybil.com/v1",
                    "OPENAI_API_KEY": "{SYBIL_API_KEY}"},
        "trayectoria": ".mini.traj.json",
        "nota": "pide modelo naming: --modelo zai-org/GLM-5.3-Flash (DeepSeek no responde via litellm)",
    },
    "opencode": {
        "programa": [OPENCODE_BIN, "run", "--pure", "--auto", "--format", "json",
                     "--dir", "{dir}", "-m", "opencode-go/{modelo}",
                     "--variant", "{razonamiento}", "{prompt}"],
        "formato": "opencode-json",
        "entorno": {"OPENCODE_GO_API_KEY": "{OPENCODE_GO_API_KEY}",
                    "OPENCODE_CONFIG": str(RAIZ / "adaptadores" / "opencode-go.json"),
                    "XDG_DATA_HOME": "{dir}/.xdg-data",
                    "XDG_STATE_HOME": "{dir}/.xdg-state",
                    "XDG_CACHE_HOME": "{dir}/.xdg-cache"},
        "nota": "CLI real opencode 1.19.6 (OPENCODE_BIN) con proveedor opencode-go (mismo modelo hy4-flash que bench-v2); config versionada adaptadores/opencode-go.json; --variant {razonamiento} iguala el nivel de razonamiento con el harness (V87). La medición histórica de bench-v1 (2026-12-25) usó el proveedor sybil",
    },
    "harness-opencode-go": {
        "programa": ["{bin}", "run", "--provider", "opencode-go", "--modelo", "{modelo}",
                     "--dir", "{dir}", "--prompt", "{prompt}", "--json",
                     "--modo", "autonomo", "--razonamiento", "{razonamiento}"],
        "formato": "harness-json",
        "entorno": {"OPENCODE_GO_API_KEY": "{OPENCODE_GO_API_KEY}"},
        "nota": "usa glory-harness (no el CLI opencode) con el proveedor opencode-go (hy4-flash); sin sybil",
    },
    "jcode": {"bloqueado": "auth-test 401 y run se queda en 'sending request' (V15)"},
}


def leer_clave_usuario(nombre):
    """Valor de CLAVE en ~/.glory-harness.env, o cadena vacia si no esta."""
    try:
        for linea in ENV_USUARIO.read_text(encoding="utf-8", errors="replace").splitlines():
            clave, sep, valor = linea.partition("=")
            if sep and clave.strip() == nombre:
                return valor.strip().strip('"').strip("'")
    except OSError:
        pass
    return ""


def resolver_referencia(nombre):
    ref = REFERENCIAS.get(nombre)
    if ref is None:
        raise SystemExit(f"bench-v1: referencia desconocida: {nombre} (hay: {', '.join(REFERENCIAS)})")
    if ref.get("bloqueado"):
        raise SystemExit(f"bench-v1: referencia {nombre} bloqueada: {ref['bloqueado']}")
    return ref


def entorno_referencia(ref, ws):
    """os.environ mas las variables del adaptador; {VAR} sale de entorno o .env y {dir} del workspace."""
    env = dict(os.environ)
    for clave, plantilla in ref.get("entorno", {}).items():
        valor = plantilla.replace("{dir}", str(ws))
        if valor.startswith("{") and valor.endswith("}"):
            var = valor[1:-1]
            valor = env.get(var) or leer_clave_usuario(var)
        if valor:
            env[clave] = valor
    return env


def ratio_cache(tokens_cache, tokens_prompt):
    """Fracción del prompt servida desde caché (0.0 si no hubo prompt)."""
    return round(tokens_cache / tokens_prompt, 4) if tokens_prompt else 0.0


def uso_trayectoria(ruta):
    """Tokens, llamadas y tools del trajectory JSON de mini-swe-agent."""
    try:
        datos = json.loads(Path(ruta).read_text(encoding="utf-8", errors="replace"))
    except (OSError, ValueError):
        return {}
    prompt = completion = cache = llamadas = tools = 0
    for mensaje in datos.get("messages", []):
        if mensaje.get("role") != "assistant":
            continue
        uso = ((mensaje.get("extra") or {}).get("response") or {}).get("usage") or {}
        if uso:
            prompt += int(uso.get("prompt_tokens") or 0)
            completion += int(uso.get("completion_tokens") or 0)
            detalles = uso.get("prompt_tokens_details") or {}
            cache += int(detalles.get("cached_tokens")
                         or uso.get("cache_read_input_tokens") or 0)
            llamadas += 1
        tools += len(mensaje.get("tool_calls") or [])
    if not llamadas:
        stats = (datos.get("info") or {}).get("model_stats") or {}
        llamadas = int(stats.get("api_calls") or 0)
    return {"tokens_prompt": prompt, "tokens_complecion": completion,
            "tokens_cache": cache, "cache_ratio": ratio_cache(cache, prompt),
            "llamadas": llamadas, "tools": tools}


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


def evaluar_check(check, ws, fixture, salida, detalle_max=200):
    tipo = check["tipo"]
    if tipo == "comando":
        cmd = comando_python(list(check["cmd"]), ws)
        if cmd and cmd[0] == "bash":
            cmd[0] = bash_de_confianza()
        # El workspace en PYTHONPATH: `-c` y `-m` importan los módulos del
        # fixture en cualquier instalación de Python (algunas arrancan sin cwd).
        env = dict(os.environ)
        env["PYTHONPATH"] = str(ws) + os.pathsep + env.get("PYTHONPATH", "")
        try:
            r = correr(cmd, cwd=ws, timeout=120, env=env)
        except subprocess.TimeoutExpired:
            return False, "timeout 120s en el check"
        detalle = (r.stdout + r.stderr).strip()[-detalle_max:]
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
    ref = resolver_referencia(args.ref) if args.ref else None
    es_referencia = bool(ref or args.comando)
    entorno = entorno_referencia(ref, ws) if ref else dict(os.environ)
    if es_referencia:
        # Git Bash exporta PWD del repo; si no se fija al workspace, tools como
        # opencode resuelven rutas relativas contra el repo (ensuciaba fixtures).
        entorno["PWD"] = str(ws)
        entorno["OLDPWD"] = str(ws)
    if ref:
        cmd = [
            parte.replace("{prompt}", tarea["prompt"]).replace("{dir}", str(ws))
            .replace("{modelo}", args.modelo).replace("{bin}", args.bin)
            .replace("{razonamiento}", args.razonamiento or "none")
            for parte in ref["programa"]
        ]
    elif args.comando:
        # Referencia ad hoc: plantilla con {prompt} y {dir}; sin uso de tokens.
        cmd = [
            parte.replace("{prompt}", tarea["prompt"]).replace("{dir}", str(ws))
            for parte in shlex.split(args.comando)
        ]
    else:
        cmd = shlex.split(args.bin) + [
            "run", "--provider", args.provider, "--modelo", args.modelo,
            "--dir", str(ws), "--prompt", tarea["prompt"], "--json",
        ]
        if args.modo:
            cmd += ["--modo", args.modo]
        if args.razonamiento:
            cmd += ["--razonamiento", args.razonamiento]
    trayectoria = ws / ref["trayectoria"] if ref and ref.get("trayectoria") else None

    def uso_de_referencia():
        return uso_trayectoria(trayectoria) if trayectoria else {}

    inicio = time.monotonic()
    try:
        # Las referencias trabajan sobre el directorio actual: el workspace de la tarea.
        r = correr(cmd, timeout=args.timeout, cwd=ws if es_referencia else None, env=entorno)
    except subprocess.TimeoutExpired:
        uso = uso_de_referencia()
        return {"texto": "", "tools": uso.get("tools", 0), "ok": False, "uso": uso,
                "error": f"timeout {args.timeout}s"}, time.monotonic() - inicio
    dt = time.monotonic() - inicio
    if es_referencia:
        uso = uso_de_referencia()
        texto = r.stdout
        if ref and ref.get("formato") == "opencode-json":
            leido = interpretar_opencode_json(r.stdout)
            texto, uso = leido["texto"], leido["uso"]
        elif ref and ref.get("formato") == "harness-json":
            leido = interpretar_harness_json(r.stdout)
            texto, uso = leido["texto"], leido["uso"]
        return {"texto": texto, "tools": uso.get("tools", 0), "ok": r.returncode == 0, "uso": uso,
                "error": ("" if r.returncode == 0 else (r.stderr or "").strip()[-300:])}, dt
    try:
        return json.loads(r.stdout), dt
    except ValueError:
        return {"texto": r.stdout.strip(), "tools": [], "ok": r.returncode == 0, "uso": {},
                "error": (r.stderr or "").strip()[-300:]}, dt


def interpretar_harness_json(salida):
    """Salida de `glory-harness run --json`: texto, tools y uso del turno."""
    try:
        datos = json.loads(salida)
    except ValueError:
        return {"texto": salida.strip(), "uso": {}, "ok": False}
    uso = datos.get("uso") or {}
    tools = datos.get("tools") or []
    n_tools = len(tools) if isinstance(tools, list) else 0
    return {
        "texto": datos.get("texto") or "",
        "ok": bool(datos.get("ok", False)),
        "uso": {
            "tokens_prompt": int(uso.get("tokens_prompt") or 0),
            "tokens_complecion": int(uso.get("tokens_complecion") or 0),
            "tokens_cache": int(uso.get("tokens_cache") or 0),
            "cache_ratio": float(uso.get("cache_ratio") or 0.0),
            "llamadas": int(uso.get("llamadas") or 0),
            "tools": n_tools,
        },
    }


def interpretar_opencode_json(salida):
    """Eventos de `opencode run --format json`: texto final y uso por paso.

    `step_finish` separa el prompt en `input` (no cacheado) y
    `cache.read`/`cache.write`; el total de prompt es la suma de los tres,
    igual que `usage.prompt_tokens` del harness. Contar solo `input` fue el
    error de V20 (opencode parecia usar 3,7x menos tokens de prompt).
    `reasoning` es salida del modelo y suma a completion. `cache.read` es lo
    servido desde caché; `cache.write` es prompt nuevo que se guarda, no
    acierto, así que el ratio es `cache.read / prompt total`.
    """
    textos, prompt, completion, cache, llamadas, tools = [], 0, 0, 0, 0, 0
    for linea in salida.splitlines():
        try:
            evento = json.loads(linea)
        except ValueError:
            continue
        tipo = evento.get("type", "")
        parte = evento.get("part") or {}
        if tipo == "text":
            textos.append(parte.get("text") or "")
        elif tipo == "step_finish":
            tokens = parte.get("tokens") or {}
            cache_paso = tokens.get("cache") or {}
            leido = int(cache_paso.get("read") or 0)
            prompt += (int(tokens.get("input") or 0)
                       + leido
                       + int(cache_paso.get("write") or 0))
            cache += leido
            completion += int(tokens.get("output") or 0) + int(tokens.get("reasoning") or 0)
            llamadas += 1
        if "tool" in tipo:
            tools += 1
    uso = {"tokens_prompt": prompt, "tokens_complecion": completion,
           "tokens_cache": cache, "cache_ratio": ratio_cache(cache, prompt),
           "llamadas": llamadas, "tools": tools}
    return {"texto": "\n".join(textos), "uso": uso}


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
    tools = datos.get("tools") or 0
    n_tools = tools if isinstance(tools, int) else len(tools)
    tokens_prompt = uso.get("tokens_prompt", 0)
    tokens_cache = uso.get("tokens_cache", 0)
    return {
        "id": tarea["id"],
        "paso": all(ok for ok, _ in checks),
        "tiempo_s": round(dt, 2),
        "tokens_prompt": tokens_prompt,
        "tokens_complecion": uso.get("tokens_complecion", 0),
        "tokens_cache": tokens_cache,
        "cache_ratio": uso.get("cache_ratio", ratio_cache(tokens_cache, tokens_prompt)),
        "llamadas": uso.get("llamadas", 0),
        "tools": n_tools,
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
    ap.add_argument("--modo", default="autonomo",
                    help="modo del harness (autonomo por defecto, igual que el --auto/-y de las referencias; predeterminado pide aprobación y no edita en --json)")
    ap.add_argument("--tarea", default="", help="id o lista separada por comas (canario-v1: t01-bug-logica,t05-localizar,t06-recuperar-tool,t07-restringir)")
    grupo = ap.add_mutually_exclusive_group()
    grupo.add_argument("--comando", default="", help="plantilla de una referencia ad hoc con {prompt} y {dir}")
    grupo.add_argument("--ref", default="", help=f"referencia versionada: {', '.join(REFERENCIAS)}")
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
              f"{fila['tokens_cache']} caché ({fila['cache_ratio'] * 100:.1f}%), "
              f"{fila['llamadas']} llam., {fila['tools']} tools{extra}")
    pasan = sum(1 for r in resultados if r["paso"])
    prompt_total = sum(r["tokens_prompt"] for r in resultados)
    cache_total = sum(r["tokens_cache"] for r in resultados)
    total = {
        "bench": "bench-v1", "proveedor": args.provider, "modelo": args.modelo,
        "referencia": args.ref or ("comando" if args.comando else "glory-harness"),
        "pasan": pasan, "total": len(resultados), "tareas": resultados,
        "tokens_prompt": prompt_total, "tokens_cache": cache_total,
        "cache_ratio": ratio_cache(cache_total, prompt_total),
    }
    print(f"bench-v1: {pasan}/{len(resultados)} tareas resueltas, "
          f"{prompt_total} prompt + "
          f"{sum(r['tokens_complecion'] for r in resultados)} completion tokens, "
          f"{cache_total} caché ({ratio_cache(cache_total, prompt_total) * 100:.1f}%), "
          f"{sum(r['llamadas'] for r in resultados)} llamadas")
    if args.json:
        Path(args.json).write_text(json.dumps(total, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0 if pasan == len(resultados) else 1


if __name__ == "__main__":
    sys.exit(main())
