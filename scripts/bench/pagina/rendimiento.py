"""Secciones de rendimiento, optimización, prompt/tool schema y confianza (datos de jcode.sh)."""
from .comun import barras, esc, sparkline, tarjeta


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


def _series_rendimiento(jcode, gh):
    """Filas comparativas de rendimiento con glory-harness insertado en su lugar."""
    ram = jcode["ram_sesion_adicional_mib"]
    nota_ram = gh["ram_sesion_adicional_mib"]["nota"]
    headless = [dict(x) for x in ram["headless"]]
    headless.insert(0, {"nombre": "glory-harness", "valor": gh["ram_sesion_adicional_mib"]["headless"], "nota": nota_ram})
    interactiva = [dict(x) for x in ram["interactiva"]]
    interactiva.insert(0, {"nombre": "glory-harness", "valor": gh["ram_sesion_adicional_mib"]["interactiva"], "nota": nota_ram})
    memoria = [dict(x) for x in jcode["memoria_sesion_interactiva_mb"]]
    memoria.insert(1, {"nombre": "glory-harness", "valor": gh["ram_sesion_adicional_mib"]["interactiva"], "nota": nota_ram})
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
    return headless, interactiva, memoria, arranque, primera_entrada, primer_frame


def _tarjeta_cpu(cpu):
    return tarjeta(
        "CPU de la TUI en reposo",
        "% de un core; utime+stime de /proc/<pid>/stat (PTY con mock SSE)",
        barras([{"nombre": "glory-harness antes (V60)", "valor": cpu["reposo_antes_pct"], "nota": cpu["nota"]},
                {"nombre": "glory-harness ahora (V60b)", "valor": cpu["reposo_pct"], "nota": cpu["nota"]}],
               unidad="%", max_val=1.0, decimales=1, ordenar=False),
    )


def seccion_rendimiento(jcode, gh):
    headless, interactiva, memoria, arranque, primera_entrada, primer_frame = _series_rendimiento(jcode, gh)
    cpu = gh.get("cpu_v60b")
    lineas = [
        tarjeta("RAM por sesión adicional · headless", "MiB PSS; mediana de 5 pares (1 vs 10 sesiones); escala log", barras(headless, unidad="MiB", log=True, decimales=2)),
        tarjeta("RAM por sesión adicional · interactiva", "MiB PSS; mediana de 5 pares (1 vs 10 sesiones); escala log", barras(interactiva, unidad="MiB", log=True, decimales=2)),
        tarjeta("Memoria por sesión interactiva", "MB; todas las herramientas; lineal", barras(memoria, unidad="MB", decimales=1)),
        tarjeta("Arranque CLI (`--version`)", "ms; mediana de 3 en Linux (V0)", barras(arranque, unidad="ms", decimales=1)),
        tarjeta("Tiempo a primera entrada", "ms; 10 lanzamientos interactivos en PTY", barras(primera_entrada, unidad="ms", decimales=1)),
        tarjeta("Tiempo a primer frame", "ms; 10 lanzamientos interactivos en PTY", barras(primer_frame, unidad="ms", decimales=1)),
        _tarjeta_cpu(cpu) if cpu else "",
    ]
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Rendimiento (jcode.sh)</h2>\n'
        '<div class="grid">\n'
        + "\n".join(lineas)
        + "\n</div>"
    )


def seccion_optimizacion_html(jcode, gh, curvas):
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Inteligencia · jcode bench v1 (optimización)</h2>\n'
        '<p class="sub">Cada tarea da una implementación correcta y un verificador exhaustivo; el score son doublings de reducción de coste. Curvas: jcode vs Claude Code con Claude Opus 4.8 (ejecuciones originales 2026-07-05/06).</p>\n'
        '<div class="grid">\n'
        + seccion_optimizacion(jcode, gh, curvas)
        + "\n</div>"
    )


def seccion_prompt_tools(jcode, gh):
    prompt = [dict(x) for x in jcode["system_prompt_tokens"]]
    prompt.insert(1, {"nombre": "glory-harness", "valor": gh["system_prompt_tokens"], "nota": gh["system_prompt_nota"]})
    tools = [dict(x) for x in jcode["tool_schema_tokens"]]
    tools.insert(4, {"nombre": "glory-harness", "valor": gh["tool_schema_tokens"], "nota": gh["tool_schema_nota"]})
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Prompt y tool schema</h2>\n'
        '<div class="grid">\n'
        + tarjeta("System prompt · core", "tokens o200k_base; sin tool schemas ni contexto de runtime", barras(prompt, unidad="tok", decimales=0)) + "\n"
        + tarjeta("Tool schema", "tokens o200k_base; definiciones nativas en contexto", barras(tools, unidad="tok", decimales=0)) + "\n"
        + "</div>"
    )


def seccion_confianza(jcode):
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
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Confianza y hill-climbability (jcode)</h2>\n'
        '<div class="grid">\n'
        + tarjeta("Confidence stepping", "todos terminados vs cancelados según la confianza al asignarlos", conf_html) + "\n"
        + tarjeta("Hill-climbable goals", "rating 0–100 de cuán medible e iterable es un objetivo", hill_html) + "\n"
        + "</div>"
    )
