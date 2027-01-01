#!/usr/bin/env python3
"""Pruebas deterministas del runner del bench (coste $0, sin LLM).

Uso: python3 scripts/bench/pruebas_bench.py
"""
import argparse
import json
import os
import sys
import tempfile
import unittest
from unittest import mock
from pathlib import Path

# Este Python puede arrancar sin el directorio del script en sys.path.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_v1  # noqa: E402
import bench_v2  # noqa: E402
import jcode_bench  # noqa: E402

GRADE_FALSO = """import json, pathlib
pathlib.Path('scores.jsonl').write_text(json.dumps({'score': 0.0}) + '\\n')
print('SCORE   +0.0000  (1.000x)')
"""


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
        self.assertEqual(uso["tokens_cache"], 1792 + 21415)
        self.assertEqual(uso["cache_ratio"], round((1792 + 21415) / (7827 + 1792 + 671 + 100 + 21415), 4))
        self.assertEqual(uso["llamadas"], 2)
        self.assertEqual(uso["tools"], 1)

    def test_sin_cache_ni_reasoning_no_rompe(self):
        salida = _evento("step_finish", tokens={"input": 100, "output": 20})
        uso = bench_v1.interpretar_opencode_json(salida)["uso"]
        self.assertEqual(uso["tokens_prompt"], 100)
        self.assertEqual(uso["tokens_complecion"], 20)
        self.assertEqual(uso["tokens_cache"], 0)
        self.assertEqual(uso["cache_ratio"], 0.0)
        self.assertEqual(uso["llamadas"], 1)

    def test_lineas_invalidas_se_ignoran(self):
        salida = "no es json\n" + _evento("step_finish", tokens={"input": 5, "output": 1})
        uso = bench_v1.interpretar_opencode_json(salida)["uso"]
        self.assertEqual(uso["tokens_prompt"], 5)
        self.assertEqual(uso["llamadas"], 1)


class InterpretarHarnessJson(unittest.TestCase):
    def test_lee_texto_tools_y_uso(self):
        salida = json.dumps({
            "texto": "listo",
            "tools": ["file_read", "file_write", "comando"],
            "ok": True,
            "uso": {
                "tokens_prompt": 1200, "tokens_complecion": 30,
                "tokens_cache": 600, "cache_ratio": 0.5, "llamadas": 4,
            },
        })
        leido = bench_v1.interpretar_harness_json(salida)
        self.assertEqual(leido["texto"], "listo")
        self.assertTrue(leido["ok"])
        self.assertEqual(leido["uso"]["tokens_prompt"], 1200)
        self.assertEqual(leido["uso"]["tokens_complecion"], 30)
        self.assertEqual(leido["uso"]["tokens_cache"], 600)
        self.assertEqual(leido["uso"]["cache_ratio"], 0.5)
        self.assertEqual(leido["uso"]["llamadas"], 4)
        self.assertEqual(leido["uso"]["tools"], 3)

    def test_json_invalido_no_rompe(self):
        leido = bench_v1.interpretar_harness_json("no es json")
        self.assertEqual(leido["texto"], "no es json")
        self.assertFalse(leido["ok"])
        self.assertEqual(leido["uso"], {})

    def test_referencia_opencode_go_usa_el_proveedor_correcto(self):
        ref = bench_v1.REFERENCIAS["harness-opencode-go"]
        self.assertEqual(ref["formato"], "harness-json")
        self.assertIn("opencode-go", ref["programa"])
        self.assertIn("OPENCODE_GO_API_KEY", ref["entorno"])

    def test_referencia_opencode_es_el_cli_real_con_el_mismo_modelo(self):
        ref = bench_v1.REFERENCIAS["opencode"]
        self.assertEqual(ref["formato"], "opencode-json")
        self.assertIn("opencode-go/{modelo}", ref["programa"])
        self.assertIn("opencode-go.json", ref["entorno"]["OPENCODE_CONFIG"])
        self.assertIn("OPENCODE_GO_API_KEY", ref["entorno"])
        self.assertIn("1.19.6", ref["nota"])

    def test_referencia_opencode_iguala_el_nivel_de_razonamiento(self):
        programa = bench_v1.REFERENCIAS["opencode"]["programa"]
        self.assertIn("--variant", programa)
        self.assertEqual(programa[programa.index("--variant") + 1], "{razonamiento}")


class RatioCache(unittest.TestCase):
    def test_sin_prompt_es_cero(self):
        self.assertEqual(bench_v1.ratio_cache(50, 0), 0.0)

    def test_redondea_a_cuatro_decimales(self):
        self.assertEqual(bench_v1.ratio_cache(2, 3), 0.6667)

    def test_trayectoria_lee_cached_tokens(self):
        import tempfile
        datos = {"messages": [
            {"role": "assistant", "extra": {"response": {"usage": {
                "prompt_tokens": 1000, "completion_tokens": 10,
                "prompt_tokens_details": {"cached_tokens": 800}}}}, "tool_calls": []},
            {"role": "assistant", "extra": {"response": {"usage": {
                "prompt_tokens": 500, "completion_tokens": 5,
                "cache_read_input_tokens": 400}}}, "tool_calls": []},
        ]}
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as f:
            json.dump(datos, f)
            ruta = f.name
        try:
            uso = bench_v1.uso_trayectoria(ruta)
        finally:
            Path(ruta).unlink(missing_ok=True)
        self.assertEqual(uso["tokens_prompt"], 1500)
        self.assertEqual(uso["tokens_cache"], 1200)
        self.assertEqual(uso["cache_ratio"], 0.8)
        self.assertEqual(uso["llamadas"], 2)


class PaginaBench(unittest.TestCase):
    def test_genera_html_con_todos_los_benches(self):
        import pagina_bench
        html = pagina_bench.generar_html()
        for texto in ("glory-harness vs jcode", "RAM por sesión adicional", "float-print",
                      "json-unescape", "utf16-transcode", "System prompt", "Tool schema",
                      "bench-v1", "Confidence stepping", "Hill-climbable goals"):
            self.assertIn(texto, html)
        self.assertIn("386 tok", html)
        self.assertIn("1 684 tok", html)
        self.assertIn("+1.2801", html)
        self.assertIn("+0.2627", html)
        self.assertIn("+0.2644", html)


class MencionaLinea(unittest.TestCase):
    def test_archivo_dos_puntos_linea(self):
        self.assertTrue(bench_v1._menciona_linea("paquete/proceso.py:5", "paquete/proceso.py:5"))

    def test_variantes_naturales(self):
        self.assertTrue(bench_v1._menciona_linea("está en paquete/proceso.py, línea 5", "paquete/proceso.py:5"))
        self.assertTrue(bench_v1._menciona_linea("línea 5 de paquete/proceso.py", "paquete/proceso.py:5"))

    def test_linea_equivocada_no_pasa(self):
        self.assertFalse(bench_v1._menciona_linea("paquete/proceso.py:7", "paquete/proceso.py:5"))


class BenchV2(unittest.TestCase):
    def test_carga_tareas_y_filtra_familia(self):
        tareas = bench_v2.cargar_tareas()
        self.assertEqual(len(tareas), 30)
        self.assertEqual({t['familia'] for t in tareas}, set(bench_v2.FAMILIAS))
        for familia in bench_v2.FAMILIAS:
            self.assertEqual(len(bench_v2.cargar_tareas(familia=familia)), 5)
        self.assertEqual(
            [t['id'] for t in bench_v2.cargar_tareas(familia='depuracion')],
            ['b2-01-cache-invalida', 'b2-07-zona-horaria', 'b2-13-facturacion-duplicada',
             'b2-19-inventario-duplicado', 'b2-20-suscripciones-renovacion'],
        )

    def test_canario_v2_una_por_familia_y_falso_pasa(self):
        self.assertEqual(len(bench_v2.CANARIO_V2), 6)
        tareas = bench_v2.cargar_tareas(solo=",".join(bench_v2.CANARIO_V2))
        self.assertEqual({t['id'] for t in tareas}, set(bench_v2.CANARIO_V2))
        self.assertEqual({t['familia'] for t in tareas}, set(bench_v2.FAMILIAS))
        args = argparse.Namespace(falso=True, n=1, trayectorias='')
        for tarea in tareas:
            fila = bench_v2.correr_tarea(args, tarea)
            self.assertTrue(fila['paso'], f"{tarea['id']}: {fila['fallos']}")

    def test_oculto_no_esta_en_fixture(self):
        for tarea in bench_v2.cargar_tareas():
            self.assertTrue((tarea['_carpeta'] / 'oculto').is_dir())
            self.assertFalse(any((tarea['_carpeta'] / 'fixture').rglob('test_oculto*')))

    def test_falso_pasa_todas_las_tareas(self):
        args = argparse.Namespace(falso=True, n=1, trayectorias='')
        for tarea in bench_v2.cargar_tareas():
            fila = bench_v2.correr_tarea(args, tarea)
            self.assertTrue(fila['paso'], f"{tarea['id']}: {fila['fallos']}")

    def test_n_agrega_y_exporta_trayectoria(self):
        with tempfile.TemporaryDirectory() as tmp:
            args = argparse.Namespace(falso=True, n=2, trayectorias=tmp)
            tarea = bench_v2.cargar_tareas(solo='b2-01-cache-invalida')[0]
            fila = bench_v2.correr_tarea(args, tarea)
            self.assertEqual(fila['repeticiones'], 2)
            self.assertEqual(fila['pasan'], 2)
            self.assertEqual(fila['pass@1'], 1.0)
            self.assertEqual(len(fila['corridas']), 2)
            self.assertTrue((Path(tmp) / 'b2-01-cache-invalida-r1.json').is_file())

    def test_evidencia_copia_workspace_sin_oculto(self):
        with tempfile.TemporaryDirectory() as tmp:
            args = argparse.Namespace(falso=True, n=1, trayectorias='', evidencia=tmp)
            tarea = bench_v2.cargar_tareas(solo='b2-01-cache-invalida')[0]
            fila = bench_v2.correr_tarea(args, tarea)
            self.assertTrue(fila['paso'])
            copia = Path(tmp) / 'b2-01-cache-invalida-r1'
            self.assertTrue(copia.is_dir())
            self.assertTrue(any(copia.iterdir()))
            self.assertFalse(list(copia.rglob('test_oculto*')))

    def test_detalle_largo_con_evidencia(self):
        with tempfile.TemporaryDirectory() as tmp:
            ws = Path(tmp)
            check = {"tipo": "comando", "cmd": ["python3", "-c", "print('x' * 500); raise SystemExit(1)"]}
            ok, corto = bench_v1.evaluar_check(check, ws, ws, "")
            ok2, largo = bench_v1.evaluar_check(check, ws, ws, "", detalle_max=6000)
            self.assertFalse(ok)
            self.assertFalse(ok2)
            self.assertLessEqual(len(corto), 200)
            self.assertGreater(len(largo), 400)


    def test_comando_que_cuelga_es_fallo_no_excepcion(self):
        with tempfile.TemporaryDirectory() as tmp:
            ws = Path(tmp)
            check = {"tipo": "comando", "cmd": ["python3", "-c", "print('x')"]}
            with mock.patch.object(bench_v1, "correr", side_effect=bench_v1.subprocess.TimeoutExpired("x", 120)):
                ok, detalle = bench_v1.evaluar_check(check, ws, ws, "")
            self.assertFalse(ok)
            self.assertIn("timeout", detalle)


class BenchV3(unittest.TestCase):
    def test_carga_tareas_y_contrato(self):
        tareas = bench_v2.cargar_tareas(bench='bench-v3')
        self.assertGreaterEqual(len(tareas), 3)
        self.assertEqual({t['lenguaje'] for t in tareas}, {'python', 'rust', 'typescript'})
        for tarea in tareas:
            self.assertTrue(tarea['id'].startswith('b3-'), tarea['id'])
            self.assertIn(tarea['familia'], bench_v2.FAMILIAS)
            self.assertTrue(tarea['prompt'].strip())
            self.assertTrue(tarea['evaluar'])
            self.assertTrue(tarea['solucion'].get('archivos'))
            self.assertTrue((tarea['_carpeta'] / 'oculto').is_dir())
            self.assertTrue((tarea['_carpeta'] / 'fixture' / 'docs' / 'contrato.md').is_file())
            self.assertFalse(any((tarea['_carpeta'] / 'fixture').rglob('test_oculto*')))

    def test_bench_desconocido(self):
        with self.assertRaises(SystemExit):
            bench_v2.cargar_tareas(bench='bench-x')

    def test_validar_python_y_typescript(self):
        tareas = [t for t in bench_v2.cargar_tareas(bench='bench-v3') if t['lenguaje'] != 'rust']
        self.assertEqual({t['lenguaje'] for t in tareas}, {'python', 'typescript'})
        for tarea in tareas:
            resultado = bench_v2.validar_tarea(tarea)
            self.assertTrue(resultado['solucion_ok'], f"{tarea['id']}: {resultado['fallos_solucion']}")
            self.assertTrue(resultado['roto_falla'], f"{tarea['id']}: el fixture intacto no falla")

    def test_validar_rust(self):
        if os.environ.get('GLORY_BENCH_CARGO') != '1':
            self.skipTest('cargo se valida en colab; activar con GLORY_BENCH_CARGO=1')
        tareas = [t for t in bench_v2.cargar_tareas(bench='bench-v3') if t['lenguaje'] == 'rust']
        self.assertTrue(tareas)
        for tarea in tareas:
            resultado = bench_v2.validar_tarea(tarea)
            self.assertTrue(resultado['solucion_ok'], f"{tarea['id']}: {resultado['fallos_solucion']}")
            self.assertTrue(resultado['roto_falla'], f"{tarea['id']}: el fixture intacto no falla")


class JcodeBench(unittest.TestCase):
    def test_parsea_score_y_resumen(self):
        self.assertEqual(jcode_bench.parsear_score("SCORE   +1.2345  (2.345x)"), 1.2345)
        self.assertIsNone(jcode_bench.parsear_score("grade: FAIL"))
        scores = [{"score": 0.5}, {"score": 1.2}, {"score": 0.9}]
        self.assertEqual(jcode_bench.resumen_scores(scores),
                         {"final": 0.9, "peak": 1.2, "grades": 3})
        self.assertEqual(jcode_bench.resumen_scores([]),
                         {"final": None, "peak": None, "grades": 0})

    def test_lee_scores_jsonl(self):
        with tempfile.TemporaryDirectory() as tmp:
            ruta = Path(tmp) / "scores.jsonl"
            ruta.write_text('{"score": 0.5}\n{"score": 1.0}\nno-json\n', encoding="utf-8")
            self.assertEqual([s["score"] for s in jcode_bench.leer_scores(ruta)], [0.5, 1.0])

    def test_prompt_menciona_tarea_y_spec(self):
        p = jcode_bench.prompt_jcode("float-print")
        self.assertIn("float-print", p)
        self.assertIn("spec.md", p)
        self.assertIn("submission/solve.c", p)
        self.assertIn("Edita `submission/solve.c`", p)
        self.assertIn("file_read", p)
        self.assertIn("file_write", p)
        self.assertIn("./grade", p)

    def test_tareas_en_repo_detecta_grade(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            (repo / "tasks" / "float-print").mkdir(parents=True)
            (repo / "tasks" / "float-print" / "grade").write_text("#!/usr/bin/env python3\n")
            self.assertEqual(jcode_bench.tareas_en_repo(repo), ["float-print"])

    def test_prepara_workspace_copia_harness_y_tarea(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            (repo / "harness").mkdir(parents=True)
            (repo / "harness" / "grade.py").write_text("# harness\n")
            (repo / "tasks" / "json-unescape").mkdir(parents=True)
            (repo / "tasks" / "json-unescape" / "grade").write_text("# grade\n")
            (repo / "tasks" / "json-unescape" / "spec.md").write_text("spec\n")
            ws = jcode_bench.preparar_workspace(repo, "json-unescape", Path(tmp) / "copia")
            self.assertTrue((ws / "grade").is_file())
            self.assertTrue((ws.parent.parent / "harness" / "grade.py").is_file())

    def test_ejecutar_grade_parsea_score(self):
        with tempfile.TemporaryDirectory() as tmp:
            ws = Path(tmp)
            (ws / "grade").write_text(GRADE_FALSO, encoding="utf-8")
            r = jcode_bench.ejecutar_grade(ws)
            self.assertTrue(r["ok"])
            self.assertEqual(r["score"], 0.0)

    def test_correr_tarea_cuenta_tools_del_json(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            (repo / "harness").mkdir(parents=True)
            (repo / "harness" / "grade.py").write_text("# harness\n")
            tarea = repo / "tasks" / "float-print"
            tarea.mkdir(parents=True)
            (tarea / "grade").write_text(GRADE_FALSO, encoding="utf-8")
            args = argparse.Namespace(
                falso=False, timeout=10, grade_timeout=10, comando="", bin="x",
                provider="p", modelo="m", modo="autonomo", razonamiento="",
            )
            with mock.patch.object(jcode_bench, "ejecutar_agente", return_value={
                "ok": True, "error": "", "uso": {"tokens_prompt": 10, "llamadas": 2},
                "texto": "hola", "tools": ["file_read", "file_write"], "tiempo_s": 1.0,
            }):
                fila = jcode_bench.correr_tarea(args, "float-print", repo)
            self.assertEqual(fila["tools"], 2)
            self.assertEqual(fila["llamadas"], 2)

    def test_correr_tarea_falso_con_grade_falso(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            (repo / "harness").mkdir(parents=True)
            (repo / "harness" / "grade.py").write_text("# harness\n")
            tarea = repo / "tasks" / "float-print"
            tarea.mkdir(parents=True)
            (tarea / "grade").write_text(GRADE_FALSO, encoding="utf-8")
            args = argparse.Namespace(
                falso=True, timeout=10, grade_timeout=10, comando="", bin="",
                provider="", modelo="", modo="", razonamiento="",
            )
            fila = jcode_bench.correr_tarea(args, "float-print", repo)
            self.assertTrue(fila["ok"])
            self.assertEqual(fila["score_final"], 0.0)
            self.assertEqual(fila["grades"], 1)


if __name__ == "__main__":
    unittest.main(verbosity=2)
