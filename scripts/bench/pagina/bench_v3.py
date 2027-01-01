"""Sección bench-v3: glory-harness vs CLI real opencode en 9 tareas Python/Rust/TS (n=3)."""
from .comun import barras, esc, prompt_efectivo, tarjeta


def _par(titulo, subtitulo, par, valores, unidad="", max_val=None, decimales=None):
    gh, oc = par
    items = [
        {"nombre": "glory-harness V102", "valor": valores[0], "nota": gh["nota"]},
        {"nombre": "opencode CLI 1.19.6", "valor": valores[1], "nota": oc["nota"]},
    ]
    return tarjeta(titulo, subtitulo, barras(items, unidad=unidad, max_val=max_val, decimales=decimales, ordenar=False))


def seccion_bench_v3(bv3):
    if not bv3:
        return ""
    gh, oc = bv3["glory_harness"], bv3["opencode_cli"]
    par = (gh, oc)
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Bench propio · bench-v3 (Python, Rust y TypeScript)</h2>'
        f'<p class="sub">{esc(bv3["subtitulo"])}</p>'
        '<div class="grid2">'
        + _par("Tareas resueltas", f'9 tareas × {gh["n"]} repeticiones · todas las repeticiones deben pasar', par, (gh["pasan"], oc["pasan"]), unidad="/9", max_val=9, decimales=0)
        + _par("Corridas resueltas", "corridas individuales (tareas × repeticiones)", par, (gh["corridas_ok"], oc["corridas_ok"]), unidad=f'/{gh["corridas"]}', max_val=gh["corridas"], decimales=0)
        + _par("Tokens de prompt", "prompt total (incluye caché)", par, (gh["tokens_prompt"], oc["tokens_prompt"]), decimales=0)
        + _par("Prompt efectivo no-cacheado", "prompt total − caché", par, (prompt_efectivo(gh), prompt_efectivo(oc)), decimales=0)
        + _par("Ratio de caché", "tokens de prompt servidos desde caché", par, (gh["cache_ratio"] * 100, oc["cache_ratio"] * 100), unidad="%", max_val=100, decimales=1)
        + _par("Llamadas al LLM", "total", par, (gh["llamadas"], oc["llamadas"]), decimales=0)
        + _par("Tiempo total", "suma de las medianas de las 9 tareas (s)", par, (gh.get("tiempo_s"), oc.get("tiempo_s")), unidad="s", decimales=1)
        + "</div>"
    )
