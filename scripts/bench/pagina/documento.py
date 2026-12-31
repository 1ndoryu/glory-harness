"""Documento HTML completo: encabezado, secciones y pie."""
from .bench_v1 import seccion_bench_v1
from .bench_v2 import seccion_bench_v2
from .bench_v3 import seccion_bench_v3
from .comun import cargar, esc
from .rendimiento import (
    seccion_confianza,
    seccion_optimizacion_html,
    seccion_prompt_tools,
    seccion_rendimiento,
)
from .resumen import chips_resumen
from .sentinela import seccion_ab

_CSS = """:root {
  --bg: #ffffff; --fg: #111827; --muted: #6b7280; --line: #e5e7eb;
  --ours: #2563eb; --jcode: #111827; --other: #cbd5e1; --pending: #9ca3af;
  --win: #047857; --loss: #b91c1c; --card: #ffffff;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #0b0b0c; --fg: #f3f4f6; --muted: #9ca3af; --line: #27272a;
    --ours: #60a5fa; --jcode: #f3f4f6; --other: #3f3f46; --pending: #71717a;
    --win: #34d399; --loss: #f87171; --card: #111113;
  }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--fg); font: 14px/1.5 ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; }
main { max-width: 1040px; margin: 0 auto; padding: 40px 24px 80px; }
h1 { font-size: 28px; letter-spacing: -0.02em; margin: 0 0 6px; }
h2 { font-size: 15px; margin: 0 0 4px; letter-spacing: -0.01em; }
h3 { font-size: 14px; margin: 0 0 4px; }
.sub { color: var(--muted); font-size: 12px; margin: 0 0 12px; }
.lead { color: var(--muted); margin: 0 0 24px; max-width: 760px; }
.chips { display: flex; flex-wrap: wrap; gap: 8px; margin: 0 0 28px; }
.chip { font-size: 12px; padding: 4px 10px; border-radius: 999px; border: 1px solid var(--line); }
.chip.win { color: var(--win); border-color: color-mix(in srgb, var(--win) 35%, var(--line)); }
.chip.loss { color: var(--loss); border-color: color-mix(in srgb, var(--loss) 35%, var(--line)); }
.chip.pending { color: var(--muted); }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 16px; }
.grid2 { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 16px; }
.card { background: var(--card); border: 1px solid var(--line); border-radius: 12px; padding: 18px 20px; margin: 0 0 16px; }
.grid .card, .grid2 .card { margin: 0; }
.chart { display: grid; gap: 7px; margin-top: 10px; }
.row { display: grid; grid-template-columns: 150px 1fr 86px; align-items: center; gap: 10px; font-size: 12px; }
.track { height: 9px; background: var(--line); border-radius: 999px; overflow: hidden; }
.fill { height: 100%; border-radius: 999px; background: var(--other); }
.row.ours .fill { background: var(--ours); }
.row.jcode .fill { background: var(--jcode); }
.row.ours .name, .row.ours .val { font-weight: 600; color: var(--fg); }
.val { text-align: right; color: var(--muted); font-variant-numeric: tabular-nums; }
.fill.pending { width: 100%; background: repeating-linear-gradient(90deg, var(--line) 0 4px, transparent 4px 8px); opacity: .7; }
.spark { width: 100%; height: auto; display: block; margin: 8px 0 12px; }
.serie-jcode { fill: none; stroke: var(--jcode); stroke-width: 2; }
.serie-claude { fill: none; stroke: var(--muted); stroke-width: 2; }
.spark-label { font-size: 10px; fill: var(--muted); }
.spark-axis { font-size: 10px; fill: var(--muted); }
table { width: 100%; border-collapse: collapse; font-size: 12px; margin-top: 8px; }
th, td { text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--line); }
th { color: var(--muted); font-weight: 500; }
.num { text-align: right; font-variant-numeric: tabular-nums; }
.pending-line { font-size: 12px; color: var(--muted); margin: 10px 0 0; }
.stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; margin: 8px 0 12px; }
.stats .big { display: block; font-size: 22px; font-weight: 600; letter-spacing: -0.02em; }
.stats .sub { display: block; margin: 0; }
footer { color: var(--muted); font-size: 12px; margin-top: 32px; border-top: 1px solid var(--line); padding-top: 16px; }
a { color: var(--ours); }
code { font-size: 12px; }
@media (max-width: 560px) { .row { grid-template-columns: 110px 1fr 70px; } .stats { grid-template-columns: repeat(2, 1fr); } }"""

_DOCUMENTO = """<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>glory-harness vs jcode — benches</title>
<style>
@@CSS@@
</style>
</head>
<body>
<main>
@@PARTES@@
</main>
</body>
</html>
"""


def _encabezado(jcode, gh, bv2):
    return (
        '<h1>glory-harness vs jcode</h1>\n'
        f'<p class="lead">Todos los benches de <a href="https://jcode.sh/#open-source">jcode.sh</a> anotados y comparados con glory-harness, más el bench propio. Datos de jcode consultados el {esc(jcode["fecha_consulta"])}; mediciones propias del {esc(gh["fecha"])}. Se actualiza en cada vuelta de bench (cada 8 vueltas). n=1 = diagnóstico; publicable exige n ≥ 3 con dispersión. Prompt efectivo no-cacheado = prompt total − caché.</p>\n'
        f'<div class="chips">{chips_resumen(gh, bv2)}</div>'
    )


def _pie():
    return (
        "<footer>\n"
        "<p>Fuentes: <a href=\"https://jcode.sh/#open-source\">jcode.sh</a> · <a href=\"https://jcode.sh/jcode-bench\">jcode bench</a> · <a href=\"https://jcode.sh/benchmarks/data/session-pss-2026-12-21.txt\">datos PSS</a> · <a href=\"https://jcode.sh/benchmarks/data/jcode-bench-curves-2026-07-19.json\">curvas jcode-bench</a> · <a href=\"https://github.com/1jehuang/jcode-bench\">jcode-bench</a>.</p>\n"
        "<p>Datos propios: <code>scripts/bench/datos/glory_harness.json</code>; referencia jcode: <code>scripts/bench/datos/jcode_referencia.json</code>; curvas: <code>scripts/bench/datos/jcode_curvas.json</code>. Regenerar: <code>python scripts/bench/pagina_bench.py</code>.</p>\n"
        "<p>Notas de método: la RAM headless de glory-harness es PSS adicional por sesión en <code>glory-harness daemon</code> (1→10 sesiones, V42); la interactiva es PSS real de un proceso <code>chat --tui</code> en reposo medido en PTY (V43), no directamente comparable con el daemon de jcode. El arranque CLI es <code>--version</code>; en PTY (V43, Linux) glory-harness mide primer byte/frame, eco de primera tecla y PSS, mientras jcode publica time-to-first-input/primer frame con otra metodología. La caché de opencode es <code>cache.read / prompt total</code>; la del harness, <code>tokens_cache / tokens_prompt</code>.</p>\n"
        "</footer>"
    )


def generar_html():
    jcode = cargar("jcode_referencia.json")
    gh = cargar("glory_harness.json")
    curvas = cargar("jcode_curvas.json")
    bv2 = gh.get("bench_v2")
    partes = [
        _encabezado(jcode, gh, bv2),
        seccion_rendimiento(jcode, gh),
        seccion_optimizacion_html(jcode, gh, curvas),
        seccion_prompt_tools(jcode, gh),
        seccion_bench_v1(gh),
        seccion_bench_v2(bv2),
        seccion_bench_v3(gh.get("bench_v3")),
        seccion_ab(bv2),
        seccion_confianza(jcode),
        _pie(),
    ]
    return _DOCUMENTO.replace("@@CSS@@", _CSS).replace("@@PARTES@@", "\n\n".join(partes))
