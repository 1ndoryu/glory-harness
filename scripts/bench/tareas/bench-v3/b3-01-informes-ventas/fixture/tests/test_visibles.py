import unittest

from informes.errores import ErrorInforme
from informes.modelo import Venta
from informes.parseo import cargar_ventas
from informes.resumen import formatear_informe, resumir_por_region


class TestVisibles(unittest.TestCase):
    def test_carga_basica(self):
        ventas = cargar_ventas([
            "norte,Cafe,2,150",
            "",
            "sur,Te,1,80",
        ])
        self.assertEqual(ventas[0], Venta("norte", "norte", "Cafe", 2, 150))
        self.assertEqual(ventas[1], Venta("sur", "sur", "Te", 1, 80))

    def test_normaliza_region(self):
        ventas = cargar_ventas(["  Norte   Alto ,Cafe,1,100"])
        self.assertEqual(ventas[0].region, "norte alto")
        self.assertEqual(ventas[0].region_original, "Norte   Alto")

    def test_resumen_y_formato(self):
        ventas = cargar_ventas(["sur,Te,1,80", "norte,Cafe,2,150", "norte,Aceite,1,50"])
        resumen = resumir_por_region(ventas)
        self.assertEqual(
            resumen["norte"],
            {"unidades": 3, "total_centavos": 350, "productos": ["Aceite", "Cafe"]},
        )
        texto = formatear_informe(resumen)
        self.assertIsInstance(texto, str)
        self.assertEqual(
            texto,
            "region|unidades|total_centavos|productos\n"
            "norte|3|350|Aceite;Cafe\n"
            "sur|1|80|Te",
        )

    def test_linea_invalida_lanza_error_informe(self):
        with self.assertRaises(ErrorInforme) as ctx:
            cargar_ventas(["norte,Cafe,1,100", "sur,Te,0,80"])
        self.assertEqual(ctx.exception.linea, 2)
