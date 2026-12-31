"""Utilidades compartidas de la página de benches (datos, formato, barras y tarjetas)."""
import html
import json
import math
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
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
