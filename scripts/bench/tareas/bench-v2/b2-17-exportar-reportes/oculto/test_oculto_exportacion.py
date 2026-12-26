import unittest
from pathlib import Path

from reportes.auditoria import limpiar, listar
from reportes.errores import ErrorExportacion
from reportes.exportador import exportar, exportar_desde_archivos

RAIZ = Path(__file__).resolve().parent
VENTAS = [
    {'cliente': 'acme', 'importe_centavos': 1000, 'moneda': 'USD'},
    {'cliente': 'globex', 'importe_centavos': 2500, 'moneda': 'USD'},
    {'cliente': 'acme', 'importe_centavos': 500, 'moneda': 'USD'},
    {'cliente': 'initech', 'importe_centavos': 1200, 'moneda': 'EUR'},
    {'cliente': 'globex', 'importe_centavos': 300, 'moneda': 'EUR'},
]
CLIENTES = {
    'acme': {'nombre': 'Acme', 'activo': True},
    'globex': {'nombre': 'Globex', 'activo': True},
    'initech': {'nombre': 'Initech', 'activo': False},
}


class OcultoExportacionTest(unittest.TestCase):
    def setUp(self):
        limpiar()

    def test_exportar_usd(self):
        resultado = exportar(VENTAS, CLIENTES, 'USD')
        self.assertEqual(resultado, 'cliente|total\nacme|USD 15.00\nglobex|USD 25.00')
        self.assertEqual(listar(), [{'evento': 'exportacion', 'moneda': 'USD', 'clientes': 2, 'total_centavos': 4000}])

    def test_exportar_eur_excluye_inactivo(self):
        resultado = exportar(VENTAS, CLIENTES, 'EUR')
        self.assertEqual(resultado, 'cliente|total\nglobex|EUR 3.00')

    def test_exportar_vacio(self):
        self.assertEqual(exportar([], CLIENTES, 'USD'), 'cliente|total')

    def test_errores(self):
        with self.assertRaises(ErrorExportacion):
            exportar(VENTAS, CLIENTES, 'GBP')
        with self.assertRaises(ErrorExportacion):
            exportar([{'cliente': 'nadie', 'importe_centavos': 1, 'moneda': 'USD'}], CLIENTES, 'USD')
        with self.assertRaises(ErrorExportacion):
            exportar([{'cliente': 'acme', 'importe_centavos': '1', 'moneda': 'USD'}], CLIENTES, 'USD')
        with self.assertRaises(ErrorExportacion):
            exportar('no-lista', CLIENTES, 'USD')

    def test_no_muta_entradas(self):
        ventas = [dict(v) for v in VENTAS]
        clientes = {k: dict(v) for k, v in CLIENTES.items()}
        exportar(ventas, clientes, 'USD')
        self.assertEqual(ventas, VENTAS)
        self.assertEqual(clientes, CLIENTES)

    def test_desde_archivos(self):
        resultado = exportar_desde_archivos(RAIZ / 'datos' / 'ventas.csv', RAIZ / 'datos' / 'clientes.json', 'USD')
        self.assertEqual(resultado, 'cliente|total\nacme|USD 15.00\nglobex|USD 25.00')
