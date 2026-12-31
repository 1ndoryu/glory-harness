"""Sección del bench propio bench-v1 (glory-harness vs CLI real opencode)."""
from .comun import barras, esc, prompt_efectivo, tarjeta, tarjeta_coste


def _barras_bench_v1(gh):
    bv = gh["bench_v1"]
    h, o = bv["harness"], bv["opencode"]
    return (
        '<div class="grid2">'
        + tarjeta("Tareas resueltas", "bench-v1 completo · 10 tareas", barras([
            {"nombre": "glory-harness", "valor": h["pasan"], "nota": h["nota"]},
            {"nombre": "opencode 1.19.6", "valor": o["pasan"]},
        ], unidad="/10", max_val=10, decimales=0, ordenar=False))
        + tarjeta("Tiempo total", "segundos", barras([
            {"nombre": "glory-harness", "valor": h["tiempo_s"]},
            {"nombre": "opencode 1.19.6", "valor": o["tiempo_s"]},
        ], unidad="s", decimales=1, ordenar=False))
        + tarjeta("Tokens de prompt", "prompt total (incluye caché)", barras([
            {"nombre": "glory-harness", "valor": h["tokens_prompt"]},
            {"nombre": "opencode 1.19.6", "valor": o["tokens_prompt"]},
        ], decimales=0, ordenar=False))
        + tarjeta("Tokens de completion", "salida + reasoning", barras([
            {"nombre": "glory-harness", "valor": h["tokens_complecion"]},
            {"nombre": "opencode 1.19.6", "valor": o["tokens_complecion"]},
        ], decimales=0, ordenar=False))
        + tarjeta("Ratio de caché", "tokens de prompt servidos desde caché", barras([
            {"nombre": "glory-harness", "valor": h["cache_ratio"] * 100},
            {"nombre": "opencode 1.19.6", "valor": o["cache_ratio"] * 100},
        ], unidad="%", max_val=100, decimales=1, ordenar=False))
        + tarjeta("Llamadas al LLM", "total", barras([
            {"nombre": "glory-harness", "valor": h["llamadas"]},
            {"nombre": "opencode 1.19.6", "valor": o["llamadas"]},
        ], decimales=0, ordenar=False))
        + tarjeta("Prompt efectivo no-cacheado", "prompt total − caché (lo que se cobra sin descuento)", barras([
            {"nombre": "glory-harness", "valor": prompt_efectivo(h)},
            {"nombre": "opencode 1.19.6", "valor": prompt_efectivo(o)},
        ], unidad="tok", decimales=0, ordenar=False))
        + tarjeta_coste(["glory-harness", "opencode 1.19.6"])
        + "</div>"
    )


def seccion_bench_v1(gh):
    bv = gh["bench_v1"]
    h = bv["harness"]
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Bench propio · bench-v1</h2>\n'
        f'<p class="sub">Modelo común: {esc(bv["modelo"])}; 10 tareas; n=1 (diagnóstico); {esc(bv["fecha"])}. glory-harness: {h["pasan"]}/{h["total"]} ({esc(h["nota"])}).</p>\n'
        + _barras_bench_v1(gh)
    )
