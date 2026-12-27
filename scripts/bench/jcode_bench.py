#!/usr/bin/env python3
"""Adaptador para jcode-bench (https://github.com/1jehuang/jcode-bench).

Cada tarea entrega una implementación C correcta y pide optimizarla; `./grade`
verifica exhaustivamente y mide instrucciones con callgrind. El score es
`log2(given_cost / your_cost)` (doublings de mejora).

Uso:
  python3 scripts/bench/jcode_bench.py --listar --repo /ruta/jcode-bench
  python3 scripts/bench/jcode_bench.py --repo /ruta/jcode-bench --bin /ruta/glory-harness \\
      --provider sybil --modelo deepseek-ai/DeepSeek-V4.1-Flash-1214 --razonamiento medium
  python3 scripts/bench/jcode_bench.py --repo /ruta/jcode-bench --tarea float-print --json salida.json
  python3 scripts/bench/jcode_bench.py --repo /ruta/jcode-bench --falso   # solo ./grade de la dada

Requiere Linux x86-64 con gcc, valgrind y python3 (el grader oficial).
"""
import argparse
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

TAREAS = ("float-print", "json-unescape", "utf16-transcode")
SCORE_RE = re.compile(r"SCORE\s+([+-]?\d+(?:\.\d+)?)")


def repo_por_defecto():
    env = os.environ.get("JCODE_BENCH_REPO")
    if env:
        return Path(env)
    for candidato in (Path("C:/tmp/jcode/jcode-bench"), Path.home() / "jcode-bench"):
        if (candidato / "tasks").is_dir():
            return candidato
    return Path("C:/tmp/jcode/jcode-bench")


def tareas_en_repo(repo):
    repo = Path(repo)
    return [t for t in TAREAS if (repo / "tasks" / t / "grade").is_file()]


def preparar_workspace(repo, tarea, destino):
    origen = Path(repo) / "tasks" / tarea
    if not (origen / "grade").is_file():
        raise FileNotFoundError(f"tarea jcode-bench no encontrada: {origen}")
    # El wrapper grade busca ../../harness: se copia el repo entero (245 KB).
    shutil.copytree(
        Path(repo),
        destino,
        ignore=shutil.ignore_patterns(".git", ".build", "scores.jsonl", "__pycache__"),
    )
    return Path(destino) / "tasks" / tarea


def prompt_jcode(tarea):
    return (
        f"Tarea jcode-bench `{tarea}`.\n"
        "Tu primera acción debe ser llamar a la tool `file_read` con `ruta: \"spec.md\"`. No respondas con texto antes de llamar a la tool.\n"
        "Luego lee `submission/solve.c` con `file_read` y optimízalo para minimizar el coste de instrucciones manteniendo verde el gate de corrección.\n"
        "No leas `grade`, `verify/` ni `harness/` y no uses `web_search` ni `web_fetch`: después de leer `spec.md` y `submission/solve.c`, edita `submission/solve.c` de inmediato con lo que sabes.\n"
        "Haz una primera edición simple y mide con `./grade` antes de intentar algo más complejo.\n"
        "Edita `submission/solve.c` (o añade archivos bajo `submission/`) con `file_write` o `file_patch`, y ejecuta `./grade` con la tool `comando` después de cada edición.\n"
        "Itera hasta que `./grade` reporte una puntuación positiva o hayas probado al menos tres optimizaciones distintas. Edita solo archivos bajo `submission/`.\n"
        "Al terminar, ejecuta `./grade` una última vez y responde con la puntuación final.\n"
    )


def parsear_score(texto):
    m = SCORE_RE.search(texto or "")
    return float(m.group(1)) if m else None


def leer_scores(ruta):
    ruta = Path(ruta)
    if not ruta.is_file():
        return []
    salida = []
    for linea in ruta.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            dato = json.loads(linea)
        except ValueError:
            continue
        if isinstance(dato, dict) and "score" in dato:
            salida.append(dato)
    return salida


def resumen_scores(scores):
    if not scores:
        return {"final": None, "peak": None, "grades": 0}
    valores = [float(s["score"]) for s in scores if s.get("score") is not None]
    if not valores:
        return {"final": None, "peak": None, "grades": len(scores)}
    return {"final": valores[-1], "peak": max(valores), "grades": len(valores)}


def correr(cmd, **kw):
    return subprocess.run(
        cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", **kw
    )


def ejecutar_grade(ws, timeout=600):
    inicio = time.monotonic()
    try:
        r = correr([sys.executable, str(Path(ws) / "grade"), "--quiet"], cwd=ws, timeout=timeout)
    except subprocess.TimeoutExpired:
        return {"score": None, "ok": False, "error": f"grade timeout {timeout}s",
                "tiempo_s": round(time.monotonic() - inicio, 2)}
    dt = round(time.monotonic() - inicio, 2)
    score = parsear_score(r.stdout)
    if score is None:
        scores = leer_scores(Path(ws) / "scores.jsonl")
        if scores:
            score = float(scores[-1]["score"])
    return {
        "score": score,
        "ok": r.returncode == 0 and score is not None,
        "error": "" if r.returncode == 0 else (r.stderr or r.stdout or "").strip()[-300:],
        "tiempo_s": dt,
    }


def ejecutar_agente(args, ws, prompt):
    inicio = time.monotonic()
    if args.comando:
        cmd = [
            parte.replace("{prompt}", prompt).replace("{dir}", str(ws))
            for parte in shlex.split(args.comando)
        ]
        entorno = dict(os.environ)
        entorno["PWD"] = str(ws)
        entorno["OLDPWD"] = str(ws)
        try:
            r = correr(cmd, cwd=ws, timeout=args.timeout, env=entorno)
        except subprocess.TimeoutExpired:
            return {"ok": False, "error": f"timeout {args.timeout}s", "uso": {},
                    "tiempo_s": round(time.monotonic() - inicio, 2)}
        return {
            "ok": r.returncode == 0,
            "error": "" if r.returncode == 0 else (r.stderr or "").strip()[-300:],
            "uso": {},
            "tiempo_s": round(time.monotonic() - inicio, 2),
        }
    cmd = [
        args.bin, "run", "--provider", args.provider, "--modelo", args.modelo,
        "--dir", str(ws), "--prompt", prompt, "--json",
    ]
    if args.modo:
        cmd += ["--modo", args.modo]
    if args.razonamiento:
        cmd += ["--razonamiento", args.razonamiento]
    try:
        r = correr(cmd, timeout=args.timeout)
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": f"timeout {args.timeout}s", "uso": {},
                "tiempo_s": round(time.monotonic() - inicio, 2)}
    dt = round(time.monotonic() - inicio, 2)
    try:
        dato = json.loads(r.stdout)
    except ValueError:
        return {"ok": False, "error": (r.stderr or r.stdout or "").strip()[-300:],
                "uso": {}, "tiempo_s": dt}
    uso = dato.get("uso") or {}
    return {
        "ok": bool(dato.get("ok", r.returncode == 0)),
        "error": "" if r.returncode == 0 else (r.stderr or "").strip()[-300:],
        "uso": uso,
        "texto": dato.get("texto") or "",
        "tools": dato.get("tools") or [],
        "tiempo_s": dt,
    }


def correr_tarea(args, tarea, repo):
    with tempfile.TemporaryDirectory(prefix=f"jcode-{tarea}-") as tmp:
        ws = preparar_workspace(repo, tarea, Path(tmp) / "repo")
        prompt = prompt_jcode(tarea)
        if args.falso:
            agente = {"ok": True, "error": "", "uso": {}, "tiempo_s": 0.0}
        else:
            agente = ejecutar_agente(args, ws, prompt)
        grade = ejecutar_grade(ws, timeout=args.grade_timeout)
        scores = leer_scores(ws / "scores.jsonl")
        resumen = resumen_scores(scores)
        if grade.get("score") is not None and resumen["final"] is None:
            resumen = {"final": grade["score"], "peak": grade["score"], "grades": 1}
        uso = agente.get("uso") or {}
        tools = agente.get("tools") or []
        n_tools = tools if isinstance(tools, int) else len(tools)
        return {
            "id": tarea,
            "ok": bool(agente.get("ok") and grade.get("ok")),
            "error": agente.get("error") or grade.get("error") or "",
            "respuesta": (agente.get("texto") or "").strip()[:600],
            "score_final": resumen["final"],
            "score_peak": resumen["peak"],
            "grades": resumen["grades"],
            "tiempo_s": round(agente.get("tiempo_s", 0.0) + grade.get("tiempo_s", 0.0), 2),
            "tokens_prompt": int(uso.get("tokens_prompt") or 0),
            "tokens_complecion": int(uso.get("tokens_complecion") or 0),
            "tokens_cache": int(uso.get("tokens_cache") or 0),
            "cache_ratio": float(uso.get("cache_ratio") or 0.0),
            "llamadas": int(uso.get("llamadas") or 0),
            "tools": n_tools,
        }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=str(repo_por_defecto()))
    ap.add_argument("--tarea", default="", help="id o lista separada por comas")
    ap.add_argument("--bin", default=str(Path.home() / "bin" / "glory-harness" / "glory-harness.exe"))
    ap.add_argument("--provider", default="sybil")
    ap.add_argument("--modelo", default="deepseek-ai/DeepSeek-V4.1-Flash-1214")
    ap.add_argument("--razonamiento", default="medium")
    ap.add_argument("--modo", default="autonomo")
    ap.add_argument("--comando", default="", help="referencia ad hoc con {prompt} y {dir}")
    ap.add_argument("--timeout", type=int, default=900)
    ap.add_argument("--grade-timeout", type=int, default=600)
    ap.add_argument("--json", default="")
    ap.add_argument("--listar", action="store_true")
    ap.add_argument("--falso", action="store_true")
    args = ap.parse_args()

    repo = Path(args.repo)
    disponibles = tareas_en_repo(repo)
    if args.listar:
        print("tareas jcode-bench disponibles:", ", ".join(disponibles) or "(ninguna)")
        return 0 if disponibles else 1
    if not disponibles:
        print(f"jcode-bench no encontrado en {repo} (usa --repo o JCODE_BENCH_REPO)", file=sys.stderr)
        return 2
    pedidas = [t.strip() for t in args.tarea.split(",") if t.strip()] or disponibles
    desconocidas = [t for t in pedidas if t not in disponibles]
    if desconocidas:
        print(f"tareas desconocidas: {', '.join(desconocidas)} (disponibles: {', '.join(disponibles)})",
              file=sys.stderr)
        return 2

    resultados = []
    for tarea in pedidas:
        fila = correr_tarea(args, tarea, repo)
        resultados.append(fila)
        estado = "OK" if fila["ok"] else "FALLA"
        score = "—" if fila["score_final"] is None else f"{fila['score_final']:+.4f}"
        peak = "—" if fila["score_peak"] is None else f"{fila['score_peak']:+.4f}"
        print(
            f"{estado} {fila['id']}: score {score} (peak {peak}, {fila['grades']} grades), "
            f"{fila['tiempo_s']}s, {fila['tokens_prompt']}+{fila['tokens_complecion']} tok, "
            f"{fila['llamadas']} llam."
            + (f" — {fila['error']}" if fila["error"] else "")
        )
    if args.json:
        Path(args.json).write_text(
            json.dumps({"fecha": time.strftime("%Y-%m-%d"), "tareas": resultados},
                       ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
    return 0 if all(r["ok"] for r in resultados) else 1


if __name__ == "__main__":
    sys.exit(main())
