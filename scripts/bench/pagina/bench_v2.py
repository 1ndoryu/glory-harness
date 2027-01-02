"""Sección bench-v2: glory-harness vs referencia interna, CLI real opencode y 2.º modelo."""
from .comun import barras, esc, prompt_efectivo, tarjeta, tarjeta_coste


def _par(titulo, subtitulo, items, unidad="", max_val=None, decimales=None):
    return tarjeta(titulo, subtitulo, barras(items, unidad=unidad, max_val=max_val, decimales=decimales, ordenar=False))


def _items_vs(gh51, cal, a, b):
    return [
        {"nombre": "glory-harness", "valor": a, "nota": gh51["nota"]},
        {"nombre": "glory-harness V49 (ref. interna)", "valor": b, "nota": cal["nota"]},
    ]


def _items_cli(gh51, oc_bench, nombre_a, a, b):
    return [
        {"nombre": nombre_a, "valor": a, "nota": gh51["nota"]},
        {"nombre": "opencode CLI 1.19.6", "valor": b, "nota": oc_bench["nota"]},
    ]


def _items_canario(can, oc, a, b):
    return [
        {"nombre": "glory-harness V42", "valor": a, "nota": can.get("nota", "")},
        {"nombre": "opencode CLI 1.19.6", "valor": b, "nota": oc.get("nota", "")},
    ]


def _cards_vs(gh51, cal, gh_ver):
    if not gh51:
        return ""
    return (
        _par("Tareas resueltas", f'30 tareas · n=1 (diagnóstico) · glory-harness {gh_ver} vs glory-harness V49 (ref. interna, V50)', _items_vs(gh51, cal, gh51["pasan"], cal["pasan"]), unidad="/30", max_val=30, decimales=0)
        + _par("Tokens de prompt", "prompt total (incluye caché)", _items_vs(gh51, cal, gh51["tokens_prompt"], cal["tokens_prompt"]), decimales=0)
        + _par("Prompt efectivo no-cacheado", "prompt total − caché", _items_vs(gh51, cal, prompt_efectivo(gh51), prompt_efectivo(cal)), decimales=0)
        + _par("Tokens de completion", "salida + reasoning", _items_vs(gh51, cal, gh51["tokens_complecion"], cal["tokens_complecion"]), decimales=0)
        + _par("Ratio de caché", "tokens de prompt servidos desde caché", _items_vs(gh51, cal, gh51["cache_ratio"] * 100, cal["cache_ratio"] * 100), unidad="%", max_val=100, decimales=1)
        + _par("Llamadas al LLM", "total", _items_vs(gh51, cal, gh51["llamadas"], cal["llamadas"]), decimales=0)
        + _par("Tiempo total", "suma de las 30 tareas (s)", _items_vs(gh51, cal, gh51.get("tiempo_s"), cal.get("tiempo_s")), unidad="s", decimales=1)
        + tarjeta_coste(["glory-harness", "glory-harness V49 (ref. interna)"])
    )


def _bloque_cli_opencode(gh51, oc_bench, gh_bin_ver):
    if not (oc_bench and gh51 and oc_bench.get("medidas") == gh51.get("medidas") == 30):
        return ""
    nombre_a = f"glory-harness {gh_bin_ver}"
    return (
        f'<h3 style="font-size:14px;margin:20px 0 8px">CLI real opencode 1.19.6 vs glory-harness {gh_bin_ver} · bench-v2 30 tareas (n=1, hy4-flash)</h3>'
        '<p class="sub">Mismo modelo hy4-flash vía proveedor opencode-go; 30 tareas en 3 trozos de 10, n=1 (diagnóstico). '
        f'glory-harness {gh_bin_ver} con --razonamiento none y sentinela OFF; CLI con --pure --auto --format json, --variant none (mismo razonamiento) y --timeout 300.</p>'
        '<div class="grid2">'
        + _par("Tareas resueltas", "30 tareas · n=1 (diagnóstico)", _items_cli(gh51, oc_bench, nombre_a, gh51["pasan"], oc_bench["pasan"]), unidad="/30", max_val=30, decimales=0)
        + _par("Tokens de prompt", "prompt total (incluye caché)", _items_cli(gh51, oc_bench, nombre_a, gh51["tokens_prompt"], oc_bench["tokens_prompt"]), decimales=0)
        + _par("Prompt efectivo no-cacheado", "prompt total − caché", _items_cli(gh51, oc_bench, nombre_a, prompt_efectivo(gh51), prompt_efectivo(oc_bench)), decimales=0)
        + _par("Tokens de completion", "salida + reasoning", _items_cli(gh51, oc_bench, nombre_a, gh51["tokens_complecion"], oc_bench["tokens_complecion"]), decimales=0)
        + _par("Ratio de caché", "tokens de prompt servidos desde caché", _items_cli(gh51, oc_bench, nombre_a, gh51["cache_ratio"] * 100, oc_bench["cache_ratio"] * 100), unidad="%", max_val=100, decimales=1)
        + _par("Llamadas al LLM", "total", _items_cli(gh51, oc_bench, nombre_a, gh51["llamadas"], oc_bench["llamadas"]), decimales=0)
        + _par("Tiempo total", "suma de las 30 tareas (s)", _items_cli(gh51, oc_bench, nombre_a, gh51.get("tiempo_s"), oc_bench.get("tiempo_s")), unidad="s", decimales=1)
        + tarjeta_coste([nombre_a, "opencode CLI 1.19.6"])
        + "</div>"
    )


def _bloque_segundo_modelo(sm):
    if not sm:
        return ""
    nombre = "qwen/qwen3.8-27b (Groq)"
    return (
        '<h3 style="font-size:14px;margin:20px 0 8px">2.º modelo independiente · Groq qwen/qwen3.8-27b · canario-v2 (n=1)</h3>'
        '<p class="sub">Validación de sobreajuste: mismo canario-v2 (6 tareas) con otro proveedor y modelo, --razonamiento none, n=1 (diagnóstico). '
        + (esc(sm["subtitulo"]) if sm.get("subtitulo") else 'Groq limita a 8k TPM: b2-13 agotó --timeout 300 sin tokens.') + '</p>'
        '<div class="grid2">'
        + _par("Tareas resueltas", "6 tareas · n=1 (diagnóstico) · qwen/qwen3.8-27b", [{"nombre": nombre, "valor": sm["pasan"], "nota": sm["nota"]}], unidad="/6", max_val=6, decimales=0)
        + _par("Tokens de prompt", "prompt total (incluye caché)", [{"nombre": nombre, "valor": sm["tokens_prompt"], "nota": sm["nota"]}], decimales=0)
        + _par("Ratio de caché", "tokens de prompt servidos desde caché", [{"nombre": nombre, "valor": sm["cache_ratio"] * 100, "nota": sm["nota"]}], unidad="%", max_val=100, decimales=1)
        + _par("Llamadas al LLM", "total", [{"nombre": nombre, "valor": sm["llamadas"], "nota": sm["nota"]}], decimales=0)
        + "</div>"
    )


def _bloque_opencode_canario(bv2):
    if not (bv2.get("opencode_cli") and bv2.get("canario_v2")):
        return ""
    oc, can = bv2["opencode_cli"], bv2["canario_v2"]
    can_tiempo = (bv2.get("ab_sentinela_v42") or {}).get("off", {}).get("tiempo_s")
    return (
        '<h3 style="font-size:14px;margin:20px 0 8px">CLI real opencode 1.19.6 vs glory-harness · canario-v2 (n=1, hy4-flash)</h3>'
        '<p class="sub">Mismo modelo hy4-flash vía proveedor opencode-go; 6 tareas del canario, n=1 (diagnóstico). '
        'glory-harness V42 con --razonamiento none y sentinela OFF; CLI con --pure --auto --format json y --timeout 300.</p>'
        '<div class="grid2">'
        + _par("Tareas resueltas", "6 tareas · n=1 (diagnóstico)", _items_canario(can, oc, can["pasan"], oc["pasan"]), unidad="/6", max_val=6, decimales=0)
        + _par("Tokens de prompt", "prompt total (incluye caché)", _items_canario(can, oc, can["tokens_prompt"], oc["tokens_prompt"]), decimales=0)
        + _par("Prompt efectivo no-cacheado", "prompt total − caché", _items_canario(can, oc, prompt_efectivo(can), prompt_efectivo(oc)), decimales=0)
        + _par("Ratio de caché", "tokens de prompt servidos desde caché", _items_canario(can, oc, can["cache_ratio"] * 100, oc["cache_ratio"] * 100), unidad="%", max_val=100, decimales=1)
        + _par("Llamadas al LLM", "total", _items_canario(can, oc, can["llamadas"], oc["llamadas"]), decimales=0)
        + _par("Tiempo total", "suma de las 6 tareas (s)", _items_canario(can, oc, can_tiempo, oc.get("tiempo_s")), unidad="s", decimales=1)
        + tarjeta_coste(["glory-harness V42", "opencode CLI 1.19.6"])
        + "</div>"
    )


def seccion_bench_v2(bv2):
    if not bv2:
        return ""
    cal = bv2.get("calibracion_opencode_go") or bv2["calibracion_opencode"]
    gh51 = bv2.get("glory_harness_v106") or bv2.get("glory_harness_v104") or bv2.get("glory_harness_v102") or bv2.get("glory_harness_v94") or bv2.get("glory_harness_v82") or bv2.get("glory_harness_v74") or bv2.get("glory_harness_v66") or bv2.get("glory_harness_v58") or bv2.get("glory_harness_v51")
    gh_ver = "V106" if bv2.get("glory_harness_v106") else ("V104" if bv2.get("glory_harness_v104") else ("V102" if bv2.get("glory_harness_v102") else ("V94" if bv2.get("glory_harness_v94") else ("V82" if bv2.get("glory_harness_v82") else ("V74" if bv2.get("glory_harness_v74") else ("V66" if bv2.get("glory_harness_v66") else ("V58" if bv2.get("glory_harness_v58") else "V51")))))))
    gh_bin_ver = "V106" if bv2.get("glory_harness_v106") else ("V104" if bv2.get("glory_harness_v104") else ("V102" if bv2.get("glory_harness_v102") else ("V94" if bv2.get("glory_harness_v94") else ("V82" if bv2.get("glory_harness_v82") else ("V73" if bv2.get("glory_harness_v74") else "V65")))))
    rev57 = bv2.get("revision_v57")
    autopsia = bv2.get("autopsia_v61")
    oc_bench = bv2.get("opencode_cli_bench_v102") or bv2.get("opencode_cli_bench_v94") or bv2.get("opencode_cli_bench_v82") or bv2.get("opencode_cli_bench_v74") or bv2.get("opencode_cli_bench_v66")
    sm = bv2.get("segundo_modelo_v102") or bv2.get("segundo_modelo_v94") or bv2.get("segundo_modelo_v82") or bv2.get("segundo_modelo_v74") or bv2.get("segundo_modelo_v66")
    return (
        '<h2 style="font-size:18px;margin:28px 0 12px">Bench propio · bench-v2</h2>'
        f'<p class="sub">Modelo común: {esc(bv2["modelo"])}; {esc(bv2["fecha"])}. '
        'n=1 en todas las mediciones (diagnóstico; publicable exige n ≥ 3). '
        f'Referencia interna glory-harness V49: {cal["pasan"]}/{cal["medidas"]} (n=1, no es el CLI de opencode).'
        + (f' glory-harness: {gh51["pasan"]}/{gh51["medidas"]} ({gh_ver}).' if gh51 else "")
        + (f' --revision (V57): {rev57["pasan"]}/{rev57["medidas"]} fallos de V51 resueltos (b2-03), 12/12 disparos de la guarda, +57 % prompt; retirada en V61.' if rev57 else "")
        + (f' V61: autopsia de los 12 fallos de V58 — {autopsia["pasan"]}/{autopsia["reejecutados"]} pasan por varianza y {autopsia["estables"]} son estables ({autopsia["error_modelo"]} error del modelo, {autopsia["brecha_spec"]} brecha de spec).' if autopsia else "")
        + "</p>"
        + '<div class="grid2">'
        + _cards_vs(gh51, cal, gh_ver)
        + "</div>"
        + _bloque_opencode_canario(bv2)
        + _bloque_cli_opencode(gh51, oc_bench, gh_bin_ver)
        + _bloque_segundo_modelo(sm)
    )
