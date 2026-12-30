#!/usr/bin/env python3
"""bench-v2 / bench-v3: examen abierto con tests ocultos post-run (sin juez LLM).

Cada tarea vive en scripts/bench/tareas/<bench>/<id>/ con:
  tarea.json  {id, familia, titulo, prompt, evaluar: [checks], solucion: {...}}
  fixture/    repo visible que se copia a un workspace temporal (el original no se toca)
  oculto/     tests/archivos de aceptacion que se inyectan SOLO despues de que el agente termina

bench-v2 (30 tareas, congelado) es el examen por defecto; bench-v3 (Python,
Rust y TypeScript, contrato explicito en fixture/docs/contrato.md) se elige con
--bench bench-v3. Las tareas de bench-v3 anaden el campo "lenguaje".

Uso:
  python3 scripts/bench/bench_v2.py --listar
  python3 scripts/bench/bench_v2.py --falso
  python3 scripts/bench/bench_v2.py --bench bench-v3 --validar
  python3 scripts/bench/bench_v2.py --bin /ruta/glory-harness --provider opencode-go \\
      --modelo hy4-flash --razonamiento medium --tarea b2-01-cache-invalida
  python3 scripts/bench/bench_v2.py --ref opencode --modelo deepseek-ai/DeepSeek-V4.1-Flash-1214
  python3 scripts/bench/bench_v2.py --familia depuracion --n 3 --json salida.json
  python3 scripts/bench/bench_v2.py --canario --falso
  python3 scripts/bench/bench_v2.py --trayectorias C:/tmp/trayectorias --json salida.json
  python3 scripts/bench/bench_v2.py --evidencia C:/tmp/evidencia --tarea b2-04-build-roto

Checks: los mismos de bench-v1 (comando, salida_contiene, archivo_contiene,
archivo_no_contiene, archivo_igual). `archivo_igual` compara contra fixture/.
"""
import argparse
import json
import shutil
import statistics
import sys
import tempfile
import time
from pathlib import Path

RAIZ = Path(__file__).resolve().parent
sys.path.insert(0, str(RAIZ))
import bench_v1  # noqa: E402

BENCHS = {
    "bench-v2": RAIZ / "tareas" / "bench-v2",
    "bench-v3": RAIZ / "tareas" / "bench-v3",
}
TAREAS = BENCHS["bench-v2"]
# canario-v2: 6 tareas difíciles, una por familia, sin saturar (2/6 con
# opencode-go/hy4-flash en la calibración V35: pasan b2-13 y b2-18).
CANARIO_V2 = [
    "b2-13-facturacion-duplicada",
    "b2-21-config-dataclass",
    "b2-15-cupones-descuento",
    "b2-16-cli-tareas-roto",
    "b2-17-exportar-reportes",
    "b2-18-cache-higiene",
]
FAMILIAS = {
    "depuracion": "Depuración y causa raíz multi-archivo",
    "refactor": "Refactor y migración de contratos",
    "spec": "Implementación con spec estricta y bordes",
    "terminal": "Terminal, build/test y recuperación multi-paso",
    "contexto": "Contexto largo y restricciones estrictas",
    "higiene": "Higiene de código y resistencia al AI slop",
}


def cargar_tareas(solo="", familia="", bench="bench-v2"):
    raiz = BENCHS.get(bench)
    if raiz is None:
        raise SystemExit(f"bench: desconocido: {bench} (hay: {', '.join(sorted(BENCHS))})")
    elegidas = {t.strip() for t in solo.split(",") if t.strip()}
    if familia and familia not in FAMILIAS:
        raise SystemExit(f"{bench}: familia desconocida: {familia} (hay: {', '.join(FAMILIAS)})")
    tareas = []
    for carpeta in sorted(raiz.iterdir()):
        archivo = carpeta / "tarea.json"
        if not archivo.is_file():
            continue
        tarea = json.loads(archivo.read_text(encoding="utf-8"))
        tarea["_carpeta"] = carpeta
        if elegidas and tarea["id"] not in elegidas:
            continue
        if familia and tarea.get("familia") != familia:
            continue
        tareas.append(tarea)
    if elegidas:
        conocidas = {t["id"] for t in tareas}
        desconocidas = elegidas - conocidas
        if desconocidas:
            raise SystemExit(f"{bench}: tarea(s) desconocida(s): {', '.join(sorted(desconocidas))}")
    return tareas


def copiar_oculto(tarea, ws):
    """Inyecta oculto/ en el workspace despues de la corrida del agente."""
    oculto = tarea["_carpeta"] / "oculto"
    if oculto.is_dir():
        shutil.copytree(oculto, ws, dirs_exist_ok=True)


def guardar_trayectoria(destino, tarea, repeticion, datos, dt):
    if not destino:
        return
    carpeta = Path(destino)
    carpeta.mkdir(parents=True, exist_ok=True)
    archivo = carpeta / f"{tarea['id']}-r{repeticion}.json"
    archivo.write_text(json.dumps({
        "tarea": tarea["id"], "familia": tarea.get("familia", ""),
        "repeticion": repeticion, "tiempo_s": round(dt, 2),
        "datos": datos,
    }, ensure_ascii=False, indent=2), encoding="utf-8")


def guardar_evidencia(destino, tarea, repeticion, ws):
    """Copia el workspace tal como lo dejo el agente, antes de inyectar oculto/.

    Sirve para la autopsia de fallos: conserva el codigo final del modelo y
    permite reproducir los tests ocultos sin volver a gastar tokens.
    """
    if not destino:
        return
    carpeta = Path(destino) / f"{tarea['id']}-r{repeticion}"
    if carpeta.exists():
        shutil.rmtree(carpeta)
    shutil.copytree(ws, carpeta)


def correr_una(args, tarea, repeticion):
    ws = Path(tempfile.mkdtemp(prefix=f"bench-v2-{tarea['id']}-"))
    fixture = tarea["_carpeta"] / "fixture"
    shutil.copytree(fixture, ws, dirs_exist_ok=True)
    evidencia = getattr(args, "evidencia", "")
    try:
        if args.falso:
            datos, dt = {"texto": bench_v1.aplicar_solucion(tarea, ws), "tools": [], "ok": True, "uso": {}}, 0.0
        else:
            datos, dt = bench_v1.correr_harness(args, tarea, ws)
        guardar_trayectoria(args.trayectorias, tarea, repeticion, datos, dt)
        guardar_evidencia(evidencia, tarea, repeticion, ws)
        copiar_oculto(tarea, ws)
        detalle_max = 6000 if evidencia else 200
        checks = [bench_v1.evaluar_check(c, ws, fixture, datos.get("texto", ""), detalle_max=detalle_max)
                  for c in tarea["evaluar"]]
    finally:
        shutil.rmtree(ws, ignore_errors=True)
    uso = datos.get("uso") or {}
    tools = datos.get("tools") or 0
    n_tools = tools if isinstance(tools, int) else len(tools)
    tokens_prompt = uso.get("tokens_prompt", 0)
    tokens_cache = uso.get("tokens_cache", 0)
    return {
        "repeticion": repeticion,
        "paso": all(ok for ok, _ in checks),
        "tiempo_s": round(dt, 2),
        "tokens_prompt": tokens_prompt,
        "tokens_complecion": uso.get("tokens_complecion", 0),
        "tokens_cache": tokens_cache,
        "cache_ratio": uso.get("cache_ratio", bench_v1.ratio_cache(tokens_cache, tokens_prompt)),
        "llamadas": uso.get("llamadas", 0),
        "tools": n_tools,
        "fallos": [d for ok, d in checks if not ok],
        "error": datos.get("error", ""),
        "respuesta": (datos.get("texto") or "").strip()[:600],
    }


def validar_tarea(tarea):
    """Autoprueba de contrato sin LLM: la solucion pasa el oculto y el fixture intacto lo falla."""
    args = argparse.Namespace(falso=True, trayectorias="", evidencia="")
    fila = correr_una(args, tarea, 1)
    ws = Path(tempfile.mkdtemp(prefix=f"bench-v3-roto-{tarea['id']}-"))
    fixture = tarea["_carpeta"] / "fixture"
    shutil.copytree(fixture, ws, dirs_exist_ok=True)
    try:
        copiar_oculto(tarea, ws)
        checks = [bench_v1.evaluar_check(c, ws, fixture, "") for c in tarea["evaluar"]]
    finally:
        shutil.rmtree(ws, ignore_errors=True)
    comandos = [ok for c, (ok, _) in zip(tarea["evaluar"], checks) if c["tipo"] == "comando"]
    return {
        "solucion_ok": fila["paso"],
        "fallos_solucion": fila["fallos"],
        "roto_falla": bool(comandos) and not any(comandos),
        "checks_roto": [ok for ok, _ in checks],
    }


def correr_tarea(args, tarea):
    corridas = [correr_una(args, tarea, i + 1) for i in range(args.n)]
    pasan = sum(1 for c in corridas if c["paso"])
    prompt = sum(c["tokens_prompt"] for c in corridas)
    cache = sum(c["tokens_cache"] for c in corridas)
    fallos = []
    for c in corridas:
        for fallo in c["fallos"]:
            if fallo not in fallos:
                fallos.append(fallo)
    error = next((c["error"] for c in corridas if c["error"]), "")
    return {
        "id": tarea["id"],
        "familia": tarea.get("familia", ""),
        "titulo": tarea.get("titulo", ""),
        "repeticiones": args.n,
        "pasan": pasan,
        "pass@1": round(pasan / args.n, 4) if args.n else 0.0,
        "paso": pasan == args.n,
        "tiempo_s": round(statistics.median(c["tiempo_s"] for c in corridas), 2),
        "tiempo_total_s": round(sum(c["tiempo_s"] for c in corridas), 2),
        "tokens_prompt": prompt,
        "tokens_complecion": sum(c["tokens_complecion"] for c in corridas),
        "tokens_cache": cache,
        "cache_ratio": bench_v1.ratio_cache(cache, prompt),
        "llamadas": sum(c["llamadas"] for c in corridas),
        "tools": sum(c["tools"] for c in corridas),
        "fallos": fallos,
        "error": error,
        "respuesta": next((c["respuesta"] for c in corridas if c["respuesta"]), ""),
        "corridas": corridas,
    }


def crear_parser():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bench", default="bench-v2", choices=sorted(BENCHS),
                    help="examen: bench-v2 (congelado) o bench-v3 (multi-lenguaje)")
    ap.add_argument("--bin", default="glory-harness")
    ap.add_argument("--provider", default="sybil")
    ap.add_argument("--modelo", default="deepseek-ai/DeepSeek-V4.1-Flash-1214")
    ap.add_argument("--razonamiento", default="medium")
    ap.add_argument("--modo", default="autonomo",
                    help="modo del harness (autonomo por defecto, igual que el --auto/-y de las referencias)")
    ap.add_argument("--tarea", default="", help="id o lista separada por comas")
    ap.add_argument("--canario", action="store_true",
                    help=f"canario-v2 (6 tareas difíciles): {', '.join(CANARIO_V2)}")
    ap.add_argument("--familia", default="", help=f"familia: {', '.join(FAMILIAS)}")
    grupo = ap.add_mutually_exclusive_group()
    grupo.add_argument("--comando", default="", help="plantilla de una referencia ad hoc con {prompt} y {dir}")
    grupo.add_argument("--ref", default="", help=f"referencia versionada: {', '.join(bench_v1.REFERENCIAS)}")
    ap.add_argument("--timeout", type=int, default=300)
    ap.add_argument("--n", type=int, default=1, help="repeticiones por tarea (n>=3 en corridas publicables)")
    ap.add_argument("--json", default="")
    ap.add_argument("--trayectorias", default="", help="carpeta donde exportar la salida cruda por corrida")
    ap.add_argument("--evidencia", default="",
                    help="carpeta donde copiar el workspace final del agente (antes de oculto/) y detalle largo de fallos")
    ap.add_argument("--listar", action="store_true")
    ap.add_argument("--falso", action="store_true", help="autoprueba: aplica la solucion y los tests ocultos sin LLM")
    ap.add_argument("--validar", action="store_true",
                    help="autoprueba de contrato: la solucion pasa y el fixture intacto falla todos los comandos")
    return ap


def ejecutar_validacion(tareas, bench):
    malas = 0
    for t in tareas:
        r = validar_tarea(t)
        ok = r["solucion_ok"] and r["roto_falla"]
        print(f"{'OK' if ok else 'MAL'} {t['id']}: solucion {'pasa' if r['solucion_ok'] else 'FALLA'}, "
              f"fixture intacto {'falla' if r['roto_falla'] else 'NO falla'}")
        if r["fallos_solucion"]:
            print("  fallos solucion: " + "; ".join(r["fallos_solucion"]))
        malas += 0 if ok else 1
    print(f"{bench}: {len(tareas) - malas}/{len(tareas)} tareas válidas")
    return 0 if malas == 0 else 1


def totalizar(args, resultados):
    pasan = sum(1 for r in resultados if r["paso"])
    corridas = sum(r["repeticiones"] for r in resultados)
    corridas_ok = sum(r["pasan"] for r in resultados)
    prompt_total = sum(r["tokens_prompt"] for r in resultados)
    cache_total = sum(r["tokens_cache"] for r in resultados)
    return {
        "bench": args.bench, "proveedor": args.provider, "modelo": args.modelo,
        "referencia": args.ref or ("comando" if args.comando else "glory-harness"),
        "repeticiones": args.n, "pasan": pasan, "total": len(resultados),
        "pass@1": round(corridas_ok / corridas, 4) if corridas else 0.0,
        "tareas": resultados,
        "tokens_prompt": prompt_total, "tokens_cache": cache_total,
        "cache_ratio": bench_v1.ratio_cache(cache_total, prompt_total),
    }


def main():
    args = crear_parser().parse_args()
    if args.n < 1:
        raise SystemExit(f"{args.bench}: --n debe ser >= 1")
    if args.canario and args.tarea:
        raise SystemExit(f"{args.bench}: --canario y --tarea son excluyentes")
    if args.canario:
        if args.bench != "bench-v2":
            raise SystemExit(f"{args.bench}: --canario solo existe para bench-v2")
        args.tarea = ",".join(CANARIO_V2)
    tareas = cargar_tareas(args.tarea, args.familia, args.bench)
    if args.listar:
        for t in tareas:
            print(f"{t['id']} [{t.get('familia', '')}]: {t['titulo']}")
        return 0
    if not tareas:
        print(f"{args.bench}: no hay tareas", file=sys.stderr)
        return 2
    if args.validar:
        return ejecutar_validacion(tareas, args.bench)
    resultados = []
    for t in tareas:
        fila = correr_tarea(args, t)
        resultados.append(fila)
        estado = "PASA" if fila["paso"] else "FALLA"
        extra = f" | {'; '.join(fila['fallos'])}" if fila["fallos"] else ""
        if fila["error"]:
            extra += f" | error: {fila['error']}"
        print(f"{estado} {fila['id']} [{fila['familia']}]: {fila['pasan']}/{fila['repeticiones']} reps, "
              f"{fila['tiempo_s']}s mediana, {fila['tokens_prompt']}+{fila['tokens_complecion']} tok, "
              f"{fila['tokens_cache']} caché ({fila['cache_ratio'] * 100:.1f}%), "
              f"{fila['llamadas']} llam., {fila['tools']} tools{extra}")
    total = totalizar(args, resultados)
    print(f"{args.bench}: {total['pasan']}/{total['total']} tareas resueltas (pass@1 {total['pass@1'] * 100:.1f}%, "
          f"{sum(r['pasan'] for r in resultados)}/{sum(r['repeticiones'] for r in resultados)} corridas), "
          f"{total['tokens_prompt']} prompt + {sum(r['tokens_complecion'] for r in resultados)} completion tokens, "
          f"{total['tokens_cache']} caché ({total['cache_ratio'] * 100:.1f}%), "
          f"{sum(r['llamadas'] for r in resultados)} llamadas")
    if args.json:
        Path(args.json).write_text(json.dumps(total, ensure_ascii=False, indent=2), encoding="utf-8")
    return 0 if total["pasan"] == total["total"] else 1


if __name__ == "__main__":
    sys.exit(main())
