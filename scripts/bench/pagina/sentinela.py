"""Sección A/B de sentinela: cuadro comparativo y bloques de barras por experimento."""
from .comun import barras_ab, esc, prompt_efectivo, tarjeta


def _ab_bloque(titulo, datos):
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


def _experimentos_ab(bv2):
    experimentos = [("A/B V34 (histórico pre-Python) · b2-13..b2-18 · deepseek", "A/B V34 (histórico pre-Python) · b2-13..b2-18 · deepseek-v4-flash", bv2["ab_sentinela"])]
    for clave, titulo in (
        ("ab_sentinela_v42", "A/B V42 (histórico pre-Python) · canario-v2 · hy4-flash"),
        ("ab_sentinela_v66", "A/B V66 (Python activo) · canario-v2 · hy4-flash · n=3"),
        ("ab_sentinela_v74", "A/B V74 (regla error-silenciado corregida) · canario-v2 · hy4-flash · n=3"),
        ("ab_sentinela_v82", "A/B V82 (vendor main 5b983db) · canario-v2 · hy4-flash · n=3"),
        ("ab_sentinela_v94", "A/B V94 (vendor main 6f5cf98) · canario-v2 · hy4-flash · n=3"),
        ("ab_sentinela_v102", "A/B V102 (vendor main f63ee48) · canario-v2 · hy4-flash · n=3"),
    ):
        if bv2.get(clave):
            experimentos.append((titulo, titulo, bv2[clave]))
    return experimentos


def _cuadro_ab(experimentos):
    filas_ab, ganados, perdidos = [], 0, 0
    for titulo, _titulo_bloque, datos in experimentos:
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
    return (
        '<table><thead><tr><th>Experimento</th><th>Modelo</th>'
        '<th class="num">Con sentinela</th><th class="num">Sin sentinela</th><th>Resultado</th></tr></thead>'
        f'<tbody>{"".join(filas_ab)}'
        '<tr><td><strong>Total</strong></td><td></td><td></td><td></td>'
        f'<td><strong>gana {ganados} · pierde {perdidos}</strong></td></tr></tbody></table>'
    )


def seccion_ab(bv2):
    if not (bv2 and bv2.get("ab_sentinela")):
        return ""
    experimentos = _experimentos_ab(bv2)
    bloques = [
        _ab_bloque(titulo_bloque, datos) for _titulo, titulo_bloque, datos in experimentos
    ]
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">A/B sentinela (opt-in)</h2>'
        '<p class="sub">Mismo modelo y tareas con sentinela encendida (GLORY_SENTINELA=1) y apagada. '
        'Históricos V34/V42 pre-Python (sentinela-core aún no analizaba .py; V64); V66, V74, V82, V94 y V102 con Python activo y n=3 (18 corridas por lado; V74 con la regla error-silenciado corregida en 9e9ccbd; V82 con vendor main 5b983db; V94 con vendor main 6f5cf98; V102 con vendor main f63ee48). '
        'En azul, el lado que gana cada métrica.</p>'
        + _cuadro_ab(experimentos)
        + "".join(bloques)
    )
