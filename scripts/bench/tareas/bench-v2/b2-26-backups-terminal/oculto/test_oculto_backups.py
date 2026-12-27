import io
import os
import tempfile
import unittest
from contextlib import redirect_stdout
from backups.cli import main
from backups.servicio import crear_backup, listar_backups

class OcultoBackupsTest(unittest.TestCase):
    def test_crear_ignora_ocultos_y_ordena(self):
        with tempfile.TemporaryDirectory() as tmp:
            origen = os.path.join(tmp, "origen")
            destino = os.path.join(tmp, "destino")
            os.makedirs(origen)
            for nombre in ("b.txt", "a.txt", ".oculto"):
                with open(os.path.join(origen, nombre), "w", encoding="utf-8") as f:
                    f.write(nombre)
            os.makedirs(os.path.join(origen, "subdir"))
            creados = crear_backup(origen, destino)
            self.assertEqual(creados, ["a.txt", "b.txt"])
            self.assertEqual(listar_backups(destino), ["a.txt", "b.txt"])
            self.assertFalse(os.path.exists(os.path.join(destino, ".oculto")))

    def test_crear_ignora_directorios_ocultos(self):
        with tempfile.TemporaryDirectory() as tmp:
            origen = os.path.join(tmp, "origen")
            destino = os.path.join(tmp, "destino")
            os.makedirs(os.path.join(origen, ".git"))
            os.makedirs(os.path.join(origen, "subdir"))
            with open(os.path.join(origen, "z.txt"), "w", encoding="utf-8") as f:
                f.write("z")
            self.assertEqual(crear_backup(origen, destino), ["z.txt"])
            self.assertEqual(listar_backups(destino), ["z.txt"])

    def test_listar_ignora_ocultos_y_subdirectorios(self):
        with tempfile.TemporaryDirectory() as tmp:
            destino = os.path.join(tmp, "destino")
            os.makedirs(os.path.join(destino, "subdir"))
            for nombre in ("b.txt", "a.txt", ".oculto"):
                with open(os.path.join(destino, nombre), "w", encoding="utf-8") as f:
                    f.write(nombre)
            self.assertEqual(listar_backups(destino), ["a.txt", "b.txt"])

    def test_listar_inexistente_vacio(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(listar_backups(os.path.join(tmp, "nope")), [])

    def test_cli_crear_y_listar(self):
        with tempfile.TemporaryDirectory() as tmp:
            origen = os.path.join(tmp, "origen")
            destino = os.path.join(tmp, "destino")
            os.makedirs(origen)
            with open(os.path.join(origen, "x.txt"), "w", encoding="utf-8") as f:
                f.write("x")
            salida = io.StringIO()
            with redirect_stdout(salida):
                self.assertEqual(main(["crear", origen, destino]), 0)
            self.assertEqual(salida.getvalue().strip(), "creados:x.txt")
            salida = io.StringIO()
            with redirect_stdout(salida):
                self.assertEqual(main(["listar", destino]), 0)
            self.assertEqual(salida.getvalue().strip(), "x.txt")

    def test_origen_inexistente(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(main(["crear", os.path.join(tmp, "nope"), os.path.join(tmp, "destino")]), 1)

    def test_argumentos_invalidos(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(main([]), 2)
            self.assertEqual(main(["crear"]), 2)
            self.assertEqual(main(["listar"]), 2)
            self.assertEqual(main(["crear", tmp, tmp, "extra"]), 2)
            self.assertEqual(main(["listar", tmp, "extra"]), 2)
