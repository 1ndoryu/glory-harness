#!/usr/bin/env python3
"""Genera la página comparativa minimalista de benches (glory-harness vs jcode y referencias).

Uso: python3 scripts/bench/pagina_bench.py [--salida docs/bench/index.html]

Lee los datos anotados en scripts/bench/datos/:
  - jcode_referencia.json  (https://jcode.sh/, consultado 2026-12-25)
  - jcode_curvas.json      (curvas por defecto jcode vs Claude Code Opus 4.8)
  - glory_harness.json     (mediciones propias; se actualiza en cada vuelta de bench)
"""
import argparse
import html
import json
import math
from pathlib import Path

RAIZ = Path(__file__).resolve().parent
DATOS = RAIZ / "datos"
SALIDA = RAIZ.parent.parent / "docs" / "bench" / "index.html"


def cargar(nombre):
    return json.loads((DATOS / nombre).read_text(encoding="utf-8"))


def esc(texto):
    return html.escape(str(texto), quote=True)


def fmt(valor, unidad="", decimales=None):
    if valor is None:
        return "pendiente"
    if decimales is None:
        decimales = 2 if isinstance(valor, float) and valor < 100 else (1 if isinstance(valor, float) else 0)
    if isinstance(valor, float):
        texto = f"{valor:,.{decimales}f}"
    else:
        texto = f"{valor:,}"
    texto = texto.replace(",", " ")
    return f"{texto} {unidad}".strip()


def clase_para(nombre):
    n = nombre.lower()
    if "glory-harness" in n:
        return "ours"
    if "jcode" in n:
        return "jcode"
    return "other"


def barras(items, unidad="", log=False, max_val=None, decimales=None, ordenar=True):
    if ordenar:
        items = sorted(items, key=lambda i: (i.get("valor") is None, i.get("valor") or 0))
    valores = [i["valor"] for i in items if i.get("valor") is not None]
    if max_val is None:
        max_val = max(valores) if valores else 1
    if log:
        positivos = [v for v in valores if v > 0]
        lo = math.log10(min(positivos) * 0.8) if positivos else 0
        hi = math.log10(max(positivos) * 1.2) if positivos else 1

        def pct(v):
            if v is None or v <= 0:
                return 0
            return max(2, min(100, (math.log10(v) - lo) / (hi - lo) * 100))
    else:
        def pct(v):
            if v is None:
                return 0
            return max(2, min(100, v / max_val * 100)) if max_val else 0

    filas = []
    for it in items:
        v = it.get("valor")
        clase = it.get("clase") or clase_para(it["nombre"])
        nota = it.get("nota", "")
        if v is None:
            relleno = '<div class="fill pending"></div>'
            val = "pendiente"
        else:
            relleno = f'<div class="fill" style="width:{pct(v):.1f}%"></div>'
            val = fmt(v, unidad, decimales)
        filas.append(
            f'<div class="row {clase}" title="{esc(nota)}">'
            f'<div class="name">{esc(it["nombre"])}</div>'
            f'<div class="track">{relleno}</div>'
            f'<div class="val">{esc(val)}</div></div>'
        )
    return '<div class="chart">' + "".join(filas) + "</div>"


def barras_ab(items, unidad="", max_val=None, decimales=None, mayor_es_mejor=True):
    """Barras de un A/B: el lado que gana la metrica va en azul (clase ours) y el otro en gris."""
    valores = [i["valor"] for i in items if i.get("valor") is not None]
    if valores:
        mejor = max(valores) if mayor_es_mejor else min(valores)
        for i in items:
            i["clase"] = "ours" if i.get("valor") == mejor else "other"
    return barras(items, unidad=unidad, max_val=max_val, decimales=decimales, ordenar=False)


def sparkline(curvas, tarea):
    series = [s for s in curvas["series"] if tarea in s["tareas"]]
    if not series:
        return ""
    max_x = max(s["tareas"][tarea]["minutes"] for s in series)
    max_y = max(s["tareas"][tarea]["best"] for s in series)
    w, h, pad = 340, 150, 30

    def x(minutos):
        return pad + (minutos / max_x) * (w - pad - 12)

    def y(score):
        return h - pad - (score / max_y) * (h - pad - 12)

    lineas, etiquetas = [], []
    for s in series:
        d = s["tareas"][tarea]
        puntos = " ".join(f"{x(m):.1f},{y(v):.1f}" for m, v in d["curve"])
        clase = "serie-jcode" if s["harness"].lower() == "jcode" else "serie-claude"
        dash = ' stroke-dasharray="5 4"' if s.get("dash") == "dashed" else ""
        lineas.append(f'<polyline points="{puntos}" class="{clase}"{dash}/>')
        etiquetas.append(
            f'<text x="{w - 12}" y="{y(d["best"]) - 4:.1f}" text-anchor="end" class="spark-label">'
            f'{esc(s["harness"])} +{d["best"]:.2f}</text>'
        )
    ejes = (
        f'<text x="{pad}" y="{h - 8}" class="spark-axis">0</text>'
        f'<text x="{w - 12}" y="{h - 8}" text-anchor="end" class="spark-axis">{max_x:.0f} min</text>'
        f'<text x="4" y="{pad}" class="spark-axis">+{max_y:.1f}</text>'
    )
    return (
        f'<svg class="spark" viewBox="0 0 {w} {h}" role="img" aria-label="curva {esc(tarea)}">'
        + "".join(lineas) + "".join(etiquetas) + ejes + "</svg>"
    )


def tarjeta(titulo, subtitulo, contenido, clase=""):
    return (
        f'<section class="card {clase}">'
        f'<h2>{esc(titulo)}</h2>'
        f'<p class="sub">{subtitulo}</p>'
        f'{contenido}</section>'
    )


def chip(estado, texto):
    return f'<span class="chip {estado}">{esc(texto)}</span>'


def prompt_efectivo(datos):
    """[V65] Prompt que el proveedor cobra sin descuento de caché: total - caché."""
    return (datos.get("tokens_prompt") or 0) - (datos.get("tokens_cache") or 0)


def tarjeta_coste(nombres):
    """[V65] Coste estimado: se muestra cuando exista tarifa pública verificada."""
    return tarjeta(
        "Coste estimado ($)",
        "USD; (prompt − caché)·tarifa_in + caché·tarifa_cache + completion·tarifa_out · "
        "pendiente: falta tarifa pública verificada",
        barras([{"nombre": n, "valor": None} for n in nombres], decimales=2, ordenar=False),
    )


def seccion_optimizacion(jcode, gh, curvas):
    tareas = jcode["optimizacion"]["tareas"]
    tarjetas = []
    for nombre in ("float-print", "json-unescape", "utf16-transcode"):
        t = tareas[nombre]
        filas = "".join(
            f'<tr><td>{i + 1}</td><td>{esc(m["herramienta"])}</td><td>{esc(m["modelo"])}</td>'
            f'<td class="num">+{m["score"]:.2f}</td><td class="num">{m["speedup"]:g}×</td></tr>'
            for i, m in enumerate(t["mejores"][:5])
        )
        pendiente = gh["optimizacion"].get(nombre)
        estado = "pendiente V41" if pendiente is None else f"{pendiente:+.4f}"
        tarjetas.append(
            f'<section class="card">'
            f'<h3>{esc(nombre)}</h3>'
            f'<p class="sub">score = doublings de reducción de coste · jcode vs Claude Code (Opus 4.8) · '
            f'{t["jcode_opus_4_8"]:.2f} vs {t["claude_code_opus_4_8"]:.2f}</p>'
            f'{sparkline(curvas, nombre)}'
            f'<table><thead><tr><th>#</th><th>Harness</th><th>Modelo</th><th class="num">Score</th><th class="num">Speedup</th></tr></thead>'
            f'<tbody>{filas}</tbody></table>'
            f'<p class="pending-line">glory-harness: <strong>{esc(estado)}</strong></p>'
            f'</section>'
        )
    return "".join(tarjetas)


def generar_html():
    jcode = cargar("jcode_referencia.json")
    gh = cargar("glory_harness.json")
    curvas = cargar("jcode_curvas.json")
    cpu = gh.get("cpu_v60b")

    ram = jcode["ram_sesion_adicional_mib"]
    headless = [dict(x) for x in ram["headless"]]
    headless.insert(0, {"nombre": "glory-harness", "valor": gh["ram_sesion_adicional_mib"]["headless"],
                        "nota": gh["ram_sesion_adicional_mib"]["nota"]})
    interactiva = [dict(x) for x in ram["interactiva"]]
    interactiva.insert(0, {"nombre": "glory-harness", "valor": gh["ram_sesion_adicional_mib"]["interactiva"],
                           "nota": gh["ram_sesion_adicional_mib"]["nota"]})

    memoria = [dict(x) for x in jcode["memoria_sesion_interactiva_mb"]]
    memoria.insert(1, {"nombre": "glory-harness", "valor": gh["ram_sesion_adicional_mib"]["interactiva"],
                       "nota": gh["ram_sesion_adicional_mib"]["nota"]})

    primera_entrada = [dict(x) for x in jcode["tiempo_primera_entrada_ms"]]
    primera_entrada.insert(0, {"nombre": "glory-harness", "valor": gh["tiempo_primera_entrada_ms"],
                               "nota": gh.get("tiempo_primera_entrada_nota", "V29 PTY")})
    primer_frame = [dict(x) for x in jcode["tiempo_primer_frame_ms"]]
    primer_frame.insert(0, {"nombre": "glory-harness", "valor": gh["tiempo_primer_frame_ms"],
                            "nota": gh.get("tiempo_primer_frame_nota", "V29 PTY")})

    arranque = [
        {"nombre": "glory-harness", "valor": gh["arranque_cli_ms"], "nota": gh["arranque_nota"]},
        {"nombre": "jcode", "valor": gh["arranque_jcode_ms"], "nota": "V0: mediana de 3 de `--version` en Linux"},
    ]

    prompt = [dict(x) for x in jcode["system_prompt_tokens"]]
    prompt.insert(1, {"nombre": "glory-harness", "valor": gh["system_prompt_tokens"],
                      "nota": gh["system_prompt_nota"]})

    tools = [dict(x) for x in jcode["tool_schema_tokens"]]
    tools.insert(4, {"nombre": "glory-harness", "valor": gh["tool_schema_tokens"],
                     "nota": gh["tool_schema_nota"]})

    bv = gh["bench_v1"]
    h, o = bv["harness"], bv["opencode"]
    bench_barras = (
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

    conf = jcode["confidence_stepping"]
    conf_filas = "".join(
        f'<tr><td>{esc(n["nivel"])}</td><td class="num">{n["terminado_pct"]:.1f}%</td>'
        f'<td class="num">{n["cancelado_pct"]:.1f}%</td></tr>'
        for n in conf["niveles"]
    )
    conf_html = (
        f'<table><thead><tr><th>Confianza al asignar</th><th class="num">Terminado</th><th class="num">Cancelado</th></tr></thead>'
        f'<tbody>{conf_filas}</tbody></table>'
        f'<p class="sub">{esc(conf["nota"])} ({conf["todos_terminados"]:,} todos de {conf["sesiones"]:,} sesiones de jcode).</p>'
        f'<p class="pending-line">glory-harness: <strong>no implementado</strong> (feature gap).</p>'
    ).replace(",", " ")

    hill = jcode["hill_climbable_goals"]
    hill_html = (
        f'<div class="stats">'
        f'<div><span class="big">{hill["media"]:.2f}</span><span class="sub">media</span></div>'
        f'<div><span class="big">{hill["mediana"]}</span><span class="sub">mediana</span></div>'
        f'<div><span class="big">{hill["bajo_gate_pct"]:.1f}%</span><span class="sub">bajo el gate</span></div>'
        f'<div><span class="big">{esc(hill["rango"])}</span><span class="sub">rango</span></div>'
        f'</div>'
        f'<p class="sub">n = {hill["n"]:,} scores de {hill["sesiones"]} sesiones de jcode.</p>'
        f'<p class="pending-line">glory-harness: <strong>no implementado</strong> (feature gap).</p>'
    ).replace(",", " ")

    bv2 = gh.get("bench_v2")
    gh_v66 = bv2.get("glory_harness_v66") if bv2 else None
    gh_v74 = bv2.get("glory_harness_v74") if bv2 else None
    gh_v82 = bv2.get("glory_harness_v82") if bv2 else None
    gh_ult = gh_v82 or gh_v74 or gh_v66
    gh_ult_ver = "V82" if gh_v82 else ("V74" if gh_v74 else "V66")
    gh_ult_bin = "V82" if gh_v82 else ("V73" if gh_v74 else "V65")
    cal_v50 = bv2.get("calibracion_opencode_go") if bv2 else None
    oc_bench = (bv2.get("opencode_cli_bench_v82") or bv2.get("opencode_cli_bench_v74") or bv2.get("opencode_cli_bench_v66")) if bv2 else None
    sm_ult = (bv2.get("segundo_modelo_v82") or bv2.get("segundo_modelo_v74") or bv2.get("segundo_modelo_v66")) if bv2 else None
    ab_balance = ""
    if bv2 and bv2.get("ab_sentinela"):
        ganados = perdidos = empates = 0
        experimentos_ab = [bv2["ab_sentinela"]] + ([bv2["ab_sentinela_v42"]] if bv2.get("ab_sentinela_v42") else [])
        for clave in ("ab_sentinela_v66", "ab_sentinela_v74", "ab_sentinela_v82"):
            if bv2.get(clave):
                experimentos_ab.append(bv2[clave])
        for datos in experimentos_ab:
            mide = lambda lado: lado.get("pass_at_1", lado["pasan"] / datos["tareas"])
            if mide(datos["on"]) > mide(datos["off"]):
                ganados += 1
            elif mide(datos["on"]) < mide(datos["off"]):
                perdidos += 1
            else:
                empates += 1
        ab_balance = f"A/B sentinela: gana {ganados} · pierde {perdidos}" + (f" · empata {empates}" if empates else "")
    resumen = "".join([
        chip("win", f"Prompt {gh['system_prompt_tokens']} vs 194 tok"),
        chip("win", f"Tools {fmt(gh['tool_schema_tokens'])} vs 4 486 tok"),
        chip("win", "RAM headless 0.02 vs 0.62 MiB"),
        chip("win" if gh["ram_sesion_adicional_mib"]["interactiva"] < 6.95 else "loss", f"RAM interactiva {gh['ram_sesion_adicional_mib']['interactiva']} vs 6.95 MiB"),
        chip("win", "Arranque 3 vs 9 ms"),
        chip("loss", "bench-v1 9/10 vs opencode 10/10"),
        chip("loss", "Caché bench-v1 75.8% vs 82.4%"),
        chip("win", "Caché canario-v2 91.4% (V42)"),
        chip("win" if gh_ult and cal_v50 and gh_ult["pasan"] >= cal_v50["pasan"] else "loss", f"bench-v2 glory-harness {gh_ult['pasan']}/{gh_ult['medidas']} vs glory-harness V49 (ref. interna) {cal_v50['pasan']}/{cal_v50['medidas']} ({gh_ult_ver}, n=1)") if gh_ult and cal_v50 else "",
        chip("loss" if oc_bench and gh_ult and oc_bench["pasan"] > gh_ult["pasan"] else "win", f"bench-v2 CLI real opencode: {oc_bench['pasan']}/{oc_bench['medidas']} vs glory-harness {gh_ult['pasan']}/{gh_ult['medidas']} ({gh_ult_ver}, n=1)") if oc_bench and gh_ult else (chip("pending", f"bench-v2 CLI real opencode: {bv2['opencode_cli']['pasan']}/{bv2['opencode_cli']['medidas']} en canario-v2 (n=1)") if bv2 and bv2.get("opencode_cli") else ""),
        chip("pending", f"2.º modelo Groq {sm_ult['modelo']}: {sm_ult['pasan']}/{sm_ult['medidas']} en canario-v2 (n=1)") if sm_ult else "",
        chip("pending", f"bench-v2 --revision retirada en V61 ({bv2['revision_v57']['pasan']}/{bv2['revision_v57']['medidas']} en V57)") if bv2 and bv2.get("revision_v57") else "",
        chip("pending", f"bench-v2 V61: {bv2['autopsia_v61']['estables']} fallos estables ({bv2['autopsia_v61']['error_modelo']} modelo, {bv2['autopsia_v61']['brecha_spec']} spec)") if bv2 and bv2.get("autopsia_v61") else "",
        chip("pending", ab_balance) if ab_balance else "",
        chip("win", "jcode-bench hy4-flash: 3/3 con score positivo"),
        chip("pending", "Confianza / hill-climbability: gap"),
    ])

    def ab_bloque(titulo, datos):
        off, on = datos["off"], datos["on"]
        n = datos["tareas"]
        reps = datos.get("n", 1)
        etiqueta_n = "n=1 (diagnóstico)" if reps == 1 else f"n={reps} repeticiones"
        resueltas = (
            tarjeta("Corridas resueltas", f'{n} tareas × {reps} reps · {esc(datos["modelo"])}', barras_ab([
                {"nombre": "sentinela OFF", "valor": off["corridas_ok"], "nota": datos["nota"]},
                {"nombre": "sentinela ON", "valor": on["corridas_ok"], "nota": datos["nota"]},
            ], unidad=f'/{off["corridas"]}', max_val=off["corridas"], decimales=0))
            if "corridas_ok" in off else ""
        )
        return (
            f'<h3 style="font-size:14px;margin:20px 0 8px">{esc(titulo)}</h3>'
            '<div class="grid2">'
            + resueltas
            + tarjeta("Tareas resueltas", f'{n} tareas · {etiqueta_n} · {esc(datos["modelo"])}', barras_ab([
                {"nombre": "sentinela OFF", "valor": off["pasan"], "nota": datos["nota"]},
                {"nombre": "sentinela ON", "valor": on["pasan"], "nota": datos["nota"]},
            ], unidad=f'/{n}', max_val=n, decimales=0))
            + tarjeta("Tokens de prompt", "prompt total (incluye caché)", barras_ab([
                {"nombre": "sentinela OFF", "valor": off["tokens_prompt"]},
                {"nombre": "sentinela ON", "valor": on["tokens_prompt"]},
            ], decimales=0, mayor_es_mejor=False))
            + tarjeta("Prompt efectivo no-cacheado", "prompt total − caché", barras_ab([
                {"nombre": "sentinela OFF", "valor": prompt_efectivo(off)},
                {"nombre": "sentinela ON", "valor": prompt_efectivo(on)},
            ], decimales=0, mayor_es_mejor=False))
            + tarjeta("Llamadas al LLM", "total", barras_ab([
                {"nombre": "sentinela OFF", "valor": off["llamadas"]},
                {"nombre": "sentinela ON", "valor": on["llamadas"]},
            ], decimales=0, mayor_es_mejor=False))
            + tarjeta("Tiempo total", "segundos", barras_ab([
                {"nombre": "sentinela OFF", "valor": off.get("tiempo_s")},
                {"nombre": "sentinela ON", "valor": on.get("tiempo_s")},
            ], unidad="s", decimales=1, mayor_es_mejor=False))
            + "</div>"
        )

    ab_html = ""
    if bv2 and bv2.get("ab_sentinela"):
        ab = bv2["ab_sentinela"]
        ab42 = bv2.get("ab_sentinela_v42")
        ab66 = bv2.get("ab_sentinela_v66")
        ab74 = bv2.get("ab_sentinela_v74")
        ab82 = bv2.get("ab_sentinela_v82")
        filas_ab, ganados, perdidos = [], 0, 0
        experimentos = [("A/B V34 (histórico pre-Python) · b2-13..b2-18 · deepseek", ab)]
        if ab42:
            experimentos.append(("A/B V42 (histórico pre-Python) · canario-v2 · hy4-flash", ab42))
        if ab66:
            experimentos.append(("A/B V66 (Python activo) · canario-v2 · hy4-flash · n=3", ab66))
        if ab74:
            experimentos.append(("A/B V74 (regla error-silenciado corregida) · canario-v2 · hy4-flash · n=3", ab74))
        if ab82:
            experimentos.append(("A/B V82 (vendor main 5b983db) · canario-v2 · hy4-flash · n=3", ab82))
        for titulo, datos in experimentos:
            off, on = datos["off"], datos["on"]
            mide_on = on.get("pass_at_1", on["pasan"] / datos["tareas"])
            mide_off = off.get("pass_at_1", off["pasan"] / datos["tareas"])
            if mide_on > mide_off:
                resultado, ganados = "gana con sentinela", ganados + 1
            elif mide_on < mide_off:
                resultado, perdidos = "pierde con sentinela", perdidos + 1
            else:
                resultado = "empate"
            if "corridas" in off:
                con, sin = f'{on["corridas_ok"]}/{on["corridas"]} ({on["pass_at_1"] * 100:.1f} %)', f'{off["corridas_ok"]}/{off["corridas"]} ({off["pass_at_1"] * 100:.1f} %)'
            else:
                con, sin = f'{on["pasan"]}/{datos["tareas"]}', f'{off["pasan"]}/{datos["tareas"]}'
            filas_ab.append(
                f'<tr><td>{esc(titulo)}</td><td>{esc(datos["modelo"])}</td>'
                f'<td class="num">{con}</td>'
                f'<td class="num">{sin}</td>'
                f'<td>{esc(resultado)}</td></tr>'
            )
        cuadro = (
            '<table><thead><tr><th>Experimento</th><th>Modelo</th>'
            '<th class="num">Con sentinela</th><th class="num">Sin sentinela</th><th>Resultado</th></tr></thead>'
            f'<tbody>{"".join(filas_ab)}'
            '<tr><td><strong>Total</strong></td><td></td><td></td><td></td>'
            f'<td><strong>gana {ganados} · pierde {perdidos}</strong></td></tr></tbody></table>'
        )
        ab_html = (
            '<h2 style="font-size:18px;margin:28px 0 12px">A/B sentinela (opt-in)</h2>'
            '<p class="sub">Mismo modelo y tareas con sentinela encendida (GLORY_SENTINELA=1) y apagada. '
            'Históricos V34/V42 pre-Python (sentinela-core aún no analizaba .py; V64); V66, V74 y V82 con Python activo y n=3 (18 corridas por lado; V74 con la regla error-silenciado corregida en 9e9ccbd; V82 con vendor main 5b983db). '
            'En azul, el lado que gana cada métrica.</p>'
            + cuadro
            + ab_bloque("A/B V34 (histórico pre-Python) · b2-13..b2-18 · deepseek-v4-flash", ab)
            + (ab_bloque("A/B V42 (histórico pre-Python) · canario-v2 · hy4-flash", ab42) if ab42 else "")
            + (ab_bloque("A/B V66 (Python activo) · canario-v2 · hy4-flash · n=3", ab66) if ab66 else "")
            + (ab_bloque("A/B V74 (regla error-silenciado corregida) · canario-v2 · hy4-flash · n=3", ab74) if ab74 else "")
            + (ab_bloque("A/B V82 (vendor main 5b983db) · canario-v2 · hy4-flash · n=3", ab82) if ab82 else "")
        )

    bench_v2_html = ""
    if bv2:
        cal = bv2.get("calibracion_opencode_go") or bv2["calibracion_opencode"]
        gh51 = bv2.get("glory_harness_v82") or bv2.get("glory_harness_v74") or bv2.get("glory_harness_v66") or bv2.get("glory_harness_v58") or bv2.get("glory_harness_v51")
        gh_ver = "V82" if bv2.get("glory_harness_v82") else ("V74" if bv2.get("glory_harness_v74") else ("V66" if bv2.get("glory_harness_v66") else ("V58" if bv2.get("glory_harness_v58") else "V51")))
        gh_bin_ver = "V82" if bv2.get("glory_harness_v82") else ("V73" if bv2.get("glory_harness_v74") else "V65")
        rev57 = bv2.get("revision_v57")
        autopsia = bv2.get("autopsia_v61")

        def card_vs(titulo, subtitulo, a, b, unidad="", max_val=None, decimales=None):
            return tarjeta(titulo, subtitulo, barras([
                {"nombre": "glory-harness", "valor": a, "nota": gh51["nota"]},
                {"nombre": "glory-harness V49 (ref. interna)", "valor": b, "nota": cal["nota"]},
            ], unidad=unidad, max_val=max_val, decimales=decimales, ordenar=False))

        opencode_bench_html = ""
        if oc_bench and gh51 and oc_bench.get("medidas") == gh51.get("medidas") == 30:
            def vs_oc30(titulo, subtitulo, a, b, unidad="", max_val=None, decimales=None):
                return tarjeta(titulo, subtitulo, barras([
                    {"nombre": f"glory-harness {gh_bin_ver}", "valor": a, "nota": gh51["nota"]},
                    {"nombre": "opencode CLI 1.19.6", "valor": b, "nota": oc_bench["nota"]},
                ], unidad=unidad, max_val=max_val, decimales=decimales, ordenar=False))

            opencode_bench_html = (
                f'<h3 style="font-size:14px;margin:20px 0 8px">CLI real opencode 1.19.6 vs glory-harness {gh_bin_ver} · bench-v2 30 tareas (n=1, hy4-flash)</h3>'
                '<p class="sub">Mismo modelo hy4-flash vía proveedor opencode-go; 30 tareas en 3 trozos de 10, n=1 (diagnóstico). '
                f'glory-harness {gh_bin_ver} con --razonamiento none y sentinela OFF; CLI con --pure --auto --format json y --timeout 300.</p>'
                '<div class="grid2">'
                + vs_oc30("Tareas resueltas", "30 tareas · n=1 (diagnóstico)", gh51["pasan"], oc_bench["pasan"], unidad="/30", max_val=30, decimales=0)
                + vs_oc30("Tokens de prompt", "prompt total (incluye caché)", gh51["tokens_prompt"], oc_bench["tokens_prompt"], decimales=0)
                + vs_oc30("Prompt efectivo no-cacheado", "prompt total − caché", prompt_efectivo(gh51), prompt_efectivo(oc_bench), decimales=0)
                + vs_oc30("Tokens de completion", "salida + reasoning", gh51["tokens_complecion"], oc_bench["tokens_complecion"], decimales=0)
                + vs_oc30("Ratio de caché", "tokens de prompt servidos desde caché", gh51["cache_ratio"] * 100, oc_bench["cache_ratio"] * 100, unidad="%", max_val=100, decimales=1)
                + vs_oc30("Llamadas al LLM", "total", gh51["llamadas"], oc_bench["llamadas"], decimales=0)
                + vs_oc30("Tiempo total", "suma de las 30 tareas (s)", gh51.get("tiempo_s"), oc_bench.get("tiempo_s"), unidad="s", decimales=1)
                + tarjeta_coste([f"glory-harness {gh_bin_ver}", "opencode CLI 1.19.6"])
                + "</div>"
            )

        segundo_modelo_html = ""
        sm = sm_ult
        if sm:
            segundo_modelo_html = (
                '<h3 style="font-size:14px;margin:20px 0 8px">2.º modelo independiente · Groq qwen/qwen3.8-27b · canario-v2 (n=1)</h3>'
                '<p class="sub">Validación de sobreajuste: mismo canario-v2 (6 tareas) con otro proveedor y modelo, --razonamiento none, n=1 (diagnóstico). '
                + (esc(sm["subtitulo"]) if sm.get("subtitulo") else 'Groq limita a 8k TPM: b2-13 agotó --timeout 300 sin tokens.') + '</p>'
                '<div class="grid2">'
                + tarjeta("Tareas resueltas", "6 tareas · n=1 (diagnóstico) · qwen/qwen3.8-27b", barras([
                    {"nombre": "qwen/qwen3.8-27b (Groq)", "valor": sm["pasan"], "nota": sm["nota"]},
                ], unidad="/6", max_val=6, decimales=0, ordenar=False))
                + tarjeta("Tokens de prompt", "prompt total (incluye caché)", barras([
                    {"nombre": "qwen/qwen3.8-27b (Groq)", "valor": sm["tokens_prompt"], "nota": sm["nota"]},
                ], decimales=0, ordenar=False))
                + tarjeta("Ratio de caché", "tokens de prompt servidos desde caché", barras([
                    {"nombre": "qwen/qwen3.8-27b (Groq)", "valor": sm["cache_ratio"] * 100, "nota": sm["nota"]},
                ], unidad="%", max_val=100, decimales=1, ordenar=False))
                + tarjeta("Llamadas al LLM", "total", barras([
                    {"nombre": "qwen/qwen3.8-27b (Groq)", "valor": sm["llamadas"], "nota": sm["nota"]},
                ], decimales=0, ordenar=False))
                + "</div>"
            )

        opencode_html = ""
        if bv2.get("opencode_cli") and bv2.get("canario_v2"):
            oc, can = bv2["opencode_cli"], bv2["canario_v2"]
            can_tiempo = (bv2.get("ab_sentinela_v42") or {}).get("off", {}).get("tiempo_s")

            def vs_oc(titulo, subtitulo, a, b, unidad="", max_val=None, decimales=None):
                return tarjeta(titulo, subtitulo, barras([
                    {"nombre": "glory-harness V42", "valor": a, "nota": can.get("nota", "")},
                    {"nombre": "opencode CLI 1.19.6", "valor": b, "nota": oc.get("nota", "")},
                ], unidad=unidad, max_val=max_val, decimales=decimales, ordenar=False))

            opencode_html = (
                '<h3 style="font-size:14px;margin:20px 0 8px">CLI real opencode 1.19.6 vs glory-harness · canario-v2 (n=1, hy4-flash)</h3>'
                '<p class="sub">Mismo modelo hy4-flash vía proveedor opencode-go; 6 tareas del canario, n=1 (diagnóstico). '
                'glory-harness V42 con --razonamiento none y sentinela OFF; CLI con --pure --auto --format json y --timeout 300.</p>'
                '<div class="grid2">'
                + vs_oc("Tareas resueltas", "6 tareas · n=1 (diagnóstico)", can["pasan"], oc["pasan"], unidad="/6", max_val=6, decimales=0)
                + vs_oc("Tokens de prompt", "prompt total (incluye caché)", can["tokens_prompt"], oc["tokens_prompt"], decimales=0)
                + vs_oc("Prompt efectivo no-cacheado", "prompt total − caché", prompt_efectivo(can), prompt_efectivo(oc), decimales=0)
                + vs_oc("Ratio de caché", "tokens de prompt servidos desde caché", can["cache_ratio"] * 100, oc["cache_ratio"] * 100, unidad="%", max_val=100, decimales=1)
                + vs_oc("Llamadas al LLM", "total", can["llamadas"], oc["llamadas"], decimales=0)
                + vs_oc("Tiempo total", "suma de las 6 tareas (s)", can_tiempo, oc.get("tiempo_s"), unidad="s", decimales=1)
                + tarjeta_coste(["glory-harness V42", "opencode CLI 1.19.6"])
                + "</div>"
            )

        bench_v2_html = (
            '<h2 style="font-size:18px;margin:28px 0 12px">Bench propio · bench-v2</h2>'
            f'<p class="sub">Modelo común: {esc(bv2["modelo"])}; {esc(bv2["fecha"])}. '
            'n=1 en todas las mediciones (diagnóstico; publicable exige n ≥ 3). '
            f'Referencia interna glory-harness V49: {cal["pasan"]}/{cal["medidas"]} (n=1, no es el CLI de opencode).'
            + (f' glory-harness: {gh51["pasan"]}/{gh51["medidas"]} ({gh_ver}).' if gh51 else "")
            + (f' --revision (V57): {rev57["pasan"]}/{rev57["medidas"]} fallos de V51 resueltos (b2-03), 12/12 disparos de la guarda, +57 % prompt; retirada en V61.' if rev57 else "")
            + (f' V61: autopsia de los 12 fallos de V58 — {autopsia["pasan"]}/{autopsia["reejecutados"]} pasan por varianza y {autopsia["estables"]} son estables ({autopsia["error_modelo"]} error del modelo, {autopsia["brecha_spec"]} brecha de spec).' if autopsia else "")
            + "</p>"
            + '<div class="grid2">'
            + (card_vs("Tareas resueltas", f'30 tareas · n=1 (diagnóstico) · glory-harness {gh_ver} vs glory-harness V49 (ref. interna, V50)', gh51["pasan"], cal["pasan"], unidad="/30", max_val=30, decimales=0) if gh51 else "")
            + (card_vs("Tokens de prompt", "prompt total (incluye caché)", gh51["tokens_prompt"], cal["tokens_prompt"], decimales=0) if gh51 else "")
            + (card_vs("Prompt efectivo no-cacheado", "prompt total − caché", prompt_efectivo(gh51), prompt_efectivo(cal), decimales=0) if gh51 else "")
            + (card_vs("Tokens de completion", "salida + reasoning", gh51["tokens_complecion"], cal["tokens_complecion"], decimales=0) if gh51 else "")
            + (card_vs("Ratio de caché", "tokens de prompt servidos desde caché", gh51["cache_ratio"] * 100, cal["cache_ratio"] * 100, unidad="%", max_val=100, decimales=1) if gh51 else "")
            + (card_vs("Llamadas al LLM", "total", gh51["llamadas"], cal["llamadas"], decimales=0) if gh51 else "")
            + (card_vs("Tiempo total", "suma de las 30 tareas (s)", gh51.get("tiempo_s"), cal.get("tiempo_s"), unidad="s", decimales=1) if gh51 else "")
            + (tarjeta_coste(["glory-harness", "glory-harness V49 (ref. interna)"]) if gh51 else "")
            + "</div>"
            + opencode_html
            + opencode_bench_html
            + segundo_modelo_html
        )

    html_doc = f"""<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>glory-harness vs jcode — benches</title>
<style>
:root {{
  --bg: #ffffff; --fg: #111827; --muted: #6b7280; --line: #e5e7eb;
  --ours: #2563eb; --jcode: #111827; --other: #cbd5e1; --pending: #9ca3af;
  --win: #047857; --loss: #b91c1c; --card: #ffffff;
}}
@media (prefers-color-scheme: dark) {{
  :root {{
    --bg: #0b0b0c; --fg: #f3f4f6; --muted: #9ca3af; --line: #27272a;
    --ours: #60a5fa; --jcode: #f3f4f6; --other: #3f3f46; --pending: #71717a;
    --win: #34d399; --loss: #f87171; --card: #111113;
  }}
}}
* {{ box-sizing: border-box; }}
body {{ margin: 0; background: var(--bg); color: var(--fg); font: 14px/1.5 ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; }}
main {{ max-width: 1040px; margin: 0 auto; padding: 40px 24px 80px; }}
h1 {{ font-size: 28px; letter-spacing: -0.02em; margin: 0 0 6px; }}
h2 {{ font-size: 15px; margin: 0 0 4px; letter-spacing: -0.01em; }}
h3 {{ font-size: 14px; margin: 0 0 4px; }}
.sub {{ color: var(--muted); font-size: 12px; margin: 0 0 12px; }}
.lead {{ color: var(--muted); margin: 0 0 24px; max-width: 760px; }}
.chips {{ display: flex; flex-wrap: wrap; gap: 8px; margin: 0 0 28px; }}
.chip {{ font-size: 12px; padding: 4px 10px; border-radius: 999px; border: 1px solid var(--line); }}
.chip.win {{ color: var(--win); border-color: color-mix(in srgb, var(--win) 35%, var(--line)); }}
.chip.loss {{ color: var(--loss); border-color: color-mix(in srgb, var(--loss) 35%, var(--line)); }}
.chip.pending {{ color: var(--muted); }}
.grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 16px; }}
.grid2 {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 16px; }}
.card {{ background: var(--card); border: 1px solid var(--line); border-radius: 12px; padding: 18px 20px; margin: 0 0 16px; }}
.grid .card, .grid2 .card {{ margin: 0; }}
.chart {{ display: grid; gap: 7px; margin-top: 10px; }}
.row {{ display: grid; grid-template-columns: 150px 1fr 86px; align-items: center; gap: 10px; font-size: 12px; }}
.track {{ height: 9px; background: var(--line); border-radius: 999px; overflow: hidden; }}
.fill {{ height: 100%; border-radius: 999px; background: var(--other); }}
.row.ours .fill {{ background: var(--ours); }}
.row.jcode .fill {{ background: var(--jcode); }}
.row.ours .name, .row.ours .val {{ font-weight: 600; color: var(--fg); }}
.val {{ text-align: right; color: var(--muted); font-variant-numeric: tabular-nums; }}
.fill.pending {{ width: 100%; background: repeating-linear-gradient(90deg, var(--line) 0 4px, transparent 4px 8px); opacity: .7; }}
.spark {{ width: 100%; height: auto; display: block; margin: 8px 0 12px; }}
.serie-jcode {{ fill: none; stroke: var(--jcode); stroke-width: 2; }}
.serie-claude {{ fill: none; stroke: var(--muted); stroke-width: 2; }}
.spark-label {{ font-size: 10px; fill: var(--muted); }}
.spark-axis {{ font-size: 10px; fill: var(--muted); }}
table {{ width: 100%; border-collapse: collapse; font-size: 12px; margin-top: 8px; }}
th, td {{ text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--line); }}
th {{ color: var(--muted); font-weight: 500; }}
.num {{ text-align: right; font-variant-numeric: tabular-nums; }}
.pending-line {{ font-size: 12px; color: var(--muted); margin: 10px 0 0; }}
.stats {{ display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; margin: 8px 0 12px; }}
.stats .big {{ display: block; font-size: 22px; font-weight: 600; letter-spacing: -0.02em; }}
.stats .sub {{ display: block; margin: 0; }}
footer {{ color: var(--muted); font-size: 12px; margin-top: 32px; border-top: 1px solid var(--line); padding-top: 16px; }}
a {{ color: var(--ours); }}
code {{ font-size: 12px; }}
@media (max-width: 560px) {{ .row {{ grid-template-columns: 110px 1fr 70px; }} .stats {{ grid-template-columns: repeat(2, 1fr); }} }}
</style>
</head>
<body>
<main>
<h1>glory-harness vs jcode</h1>
<p class="lead">Todos los benches de <a href="https://jcode.sh/#open-source">jcode.sh</a> anotados y comparados con glory-harness, más el bench propio. Datos de jcode consultados el {esc(jcode["fecha_consulta"])}; mediciones propias del {esc(gh["fecha"])}. Se actualiza en cada vuelta de bench (cada 8 vueltas). n=1 = diagnóstico; publicable exige n ≥ 3 con dispersión. Prompt efectivo no-cacheado = prompt total − caché.</p>
<div class="chips">{resumen}</div>

<h2 style="font-size:18px;margin:28px 0 12px">Rendimiento (jcode.sh)</h2>
<div class="grid">
{tarjeta("RAM por sesión adicional · headless", "MiB PSS; mediana de 5 pares (1 vs 10 sesiones); escala log", barras(headless, unidad="MiB", log=True, decimales=2))}
{tarjeta("RAM por sesión adicional · interactiva", "MiB PSS; mediana de 5 pares (1 vs 10 sesiones); escala log", barras(interactiva, unidad="MiB", log=True, decimales=2))}
{tarjeta("Memoria por sesión interactiva", "MB; todas las herramientas; lineal", barras(memoria, unidad="MB", decimales=1))}
{tarjeta("Arranque CLI (`--version`)", "ms; mediana de 3 en Linux (V0)", barras(arranque, unidad="ms", decimales=1))}
{tarjeta("Tiempo a primera entrada", "ms; 10 lanzamientos interactivos en PTY", barras(primera_entrada, unidad="ms", decimales=1))}
{tarjeta("Tiempo a primer frame", "ms; 10 lanzamientos interactivos en PTY", barras(primer_frame, unidad="ms", decimales=1))}
{tarjeta("CPU de la TUI en reposo", "% de un core; utime+stime de /proc/<pid>/stat (PTY con mock SSE)", barras([{"nombre": "glory-harness antes (V60)", "valor": cpu["reposo_antes_pct"], "nota": cpu["nota"]}, {"nombre": "glory-harness ahora (V60b)", "valor": cpu["reposo_pct"], "nota": cpu["nota"]}], unidad="%", max_val=1.0, decimales=1, ordenar=False)) if cpu else ""}
</div>

<h2 style="font-size:18px;margin:28px 0 12px">Inteligencia · jcode bench v1 (optimización)</h2>
<p class="sub">Cada tarea da una implementación correcta y un verificador exhaustivo; el score son doublings de reducción de coste. Curvas: jcode vs Claude Code con Claude Opus 4.8 (ejecuciones originales 2026-07-05/06).</p>
<div class="grid">
{seccion_optimizacion(jcode, gh, curvas)}
</div>

<h2 style="font-size:18px;margin:28px 0 12px">Prompt y tool schema</h2>
<div class="grid">
{tarjeta("System prompt · core", "tokens o200k_base; sin tool schemas ni contexto de runtime", barras(prompt, unidad="tok", decimales=0))}
{tarjeta("Tool schema", "tokens o200k_base; definiciones nativas en contexto", barras(tools, unidad="tok", decimales=0))}
</div>

<h2 style="font-size:18px;margin:28px 0 12px">Bench propio · bench-v1</h2>
<p class="sub">Modelo común: {esc(bv["modelo"])}; 10 tareas; n=1 (diagnóstico); {esc(bv["fecha"])}. glory-harness: {h["pasan"]}/{h["total"]} ({esc(h["nota"])}).</p>
{bench_barras}

{bench_v2_html}

{ab_html}

<h2 style="font-size:18px;margin:28px 0 12px">Confianza y hill-climbability (jcode)</h2>
<div class="grid">
{tarjeta("Confidence stepping", "todos terminados vs cancelados según la confianza al asignarlos", conf_html)}
{tarjeta("Hill-climbable goals", "rating 0–100 de cuán medible e iterable es un objetivo", hill_html)}
</div>

<footer>
<p>Fuentes: <a href="https://jcode.sh/#open-source">jcode.sh</a> · <a href="https://jcode.sh/jcode-bench">jcode bench</a> · <a href="https://jcode.sh/benchmarks/data/session-pss-2026-12-21.txt">datos PSS</a> · <a href="https://jcode.sh/benchmarks/data/jcode-bench-curves-2026-07-19.json">curvas jcode-bench</a> · <a href="https://github.com/1jehuang/jcode-bench">jcode-bench</a>.</p>
<p>Datos propios: <code>scripts/bench/datos/glory_harness.json</code>; referencia jcode: <code>scripts/bench/datos/jcode_referencia.json</code>; curvas: <code>scripts/bench/datos/jcode_curvas.json</code>. Regenerar: <code>python scripts/bench/pagina_bench.py</code>.</p>
<p>Notas de método: la RAM headless de glory-harness es PSS adicional por sesión en <code>glory-harness daemon</code> (1→10 sesiones, V42); la interactiva es PSS real de un proceso <code>chat --tui</code> en reposo medido en PTY (V43), no directamente comparable con el daemon de jcode. El arranque CLI es <code>--version</code>; en PTY (V43, Linux) glory-harness mide primer byte/frame, eco de primera tecla y PSS, mientras jcode publica time-to-first-input/primer frame con otra metodología. La caché de opencode es <code>cache.read / prompt total</code>; la del harness, <code>tokens_cache / tokens_prompt</code>.</p>
</footer>
</main>
</body>
</html>
"""
    return html_doc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--salida", default=str(SALIDA))
    args = ap.parse_args()
    salida = Path(args.salida)
    salida.parent.mkdir(parents=True, exist_ok=True)
    salida.write_text(generar_html(), encoding="utf-8")
    print(f"página escrita: {salida} ({salida.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
