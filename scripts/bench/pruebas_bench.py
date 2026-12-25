#!/usr/bin/env python3
"""Pruebas deterministas del runner del bench (coste $0, sin LLM).

Uso: python3 scripts/bench/pruebas_bench.py
"""
import json
import sys
import unittest
from pathlib import Path

# Este Python puede arrancar sin el directorio del script en sys.path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_v1  # noqa: E402


def _evento(tipo, **parte):
    return json.dumps({"type": tipo, "part": parte})


class InterpretarOpencodeJson(unittest.TestCase):
    def test_suma_cache_read_y_write_al_prompt(self):
        salida = "\n".join([
            _evento("step_start"),
            _evento("text", text="hola"),
            _evento("step_finish", tokens={
                "total": 9631, "input": 7827, "output": 12, "reasoning": 0,
                "cache": {"write": 0, "read": 1792},
            }),
            _evento("tool_use", tool="read"),
            _evento("step_finish", tokens={
                "total": 22299, "input": 671, "output": 8, "reasoning": 5,
                "cache": {"write": 100, "read": 21415},
            }),
        ])
        leido = bench_v1.interpretar_opencode_json(salida)
        uso = leido["uso"]
        self.assertEqual(leido["texto"], "hola")
        self.assertEqual(uso["tokens_prompt"], 7827 + 1792 + 671 + 100 + 21415)
        self.assertEqual(uso["tokens_complecion"], 12 + 8 + 5)
        self.assertEqual(uso["llamadas"], 2)
        self.assertEqual(uso["tools"], 1)

    def test_sin_cache_ni_reasoning_no_rompe(self):
        salida = _evento("step_finish", tokens={"input": 100, "output": 20})
        uso = bench_v1.interpretar_opencode_json(salida)["uso"]
        self.assertEqual(uso["tokens_prompt"], 100)
        self.assertEqual(uso["tokens_complecion"], 20)
        self.assertEqual(uso["llamadas"], 1)

    def test_lineas_invalidas_se_ignoran(self):
        salida = "no es json\n" + _evento("step_finish", tokens={"input": 5, "output": 1})
        uso = bench_v1.interpretar_opencode_json(salida)["uso"]
        self.assertEqual(uso["tokens_prompt"], 5)
        self.assertEqual(uso["llamadas"], 1)


class MencionaLinea(unittest.TestCase):
    def test_archivo_dos_puntos_linea(self):
        self.assertTrue(bench_v1._menciona_linea("paquete/proceso.py:5", "paquete/proceso.py:5"))

    def test_variantes_naturales(self):
        self.assertTrue(bench_v1._menciona_linea("está en paquete/proceso.py, línea 5", "paquete/proceso.py:5"))
        self.assertTrue(bench_v1._menciona_linea("línea 5 de paquete/proceso.py", "paquete/proceso.py:5"))

    def test_linea_equivocada_no_pasa(self):
        self.assertFalse(bench_v1._menciona_linea("paquete/proceso.py:7", "paquete/proceso.py:5"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
