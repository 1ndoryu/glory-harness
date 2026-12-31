#!/usr/bin/env python3
"""Genera la página comparativa minimalista de benches (glory-harness vs jcode y referencias).

Uso: python3 scripts/bench/pagina_bench.py [--salida docs/bench/index.html]

Lee los datos anotados en scripts/bench/datos/:
  - jcode_referencia.json  (https://jcode.sh/, consultado 2026-12-25)
  - jcode_curvas.json      (curvas por defecto jcode vs Claude Code Opus 4.8)
  - glory_harness.json     (mediciones propias; se actualiza en cada vuelta de bench)

El paquete `pagina/` (junto a este archivo) separa utilidades, secciones y
documento; aquí quedan la entrada de línea de comandos y los re-export.
"""
import argparse
import sys
from pathlib import Path

# Este Python puede arrancar sin el directorio del script en sys.path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from pagina import generar_html  # noqa: E402
from pagina.comun import SALIDA  # noqa: E402

__all__ = ["SALIDA", "generar_html", "main"]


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
