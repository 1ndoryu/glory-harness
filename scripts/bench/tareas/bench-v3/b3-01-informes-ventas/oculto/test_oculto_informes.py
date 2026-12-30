import unittest

from informes.errores import ErrorInforme
from informes.modelo import Venta
from informes.parseo import cargar_ventas
from informes.resumen import formatear_informe, resumir_por_region


class TestParseoOculto(unittest.TestCase):
    def test_carga_conserva_orden_y_omite_blancas(self):
        lineas = [
            "  norte , Cafe ,2,150",
            "",
            "   ",
            "sur,Te,1,0",
            "norte,Aceite,007,50",
        ]
        self.assertEqual(cargar_ventas(lineas), [
            Venta("norte", "norte", "Cafe", 2, 150),
            Venta("sur", "sur", "Te", 1, 0),
            Venta("norte", "norte", "Aceite", 7, 50),
        ])

    def test_normaliza_region_y_conserva_original(self):
        ventas = cargar_ventas(["  Norte   Alto ,Cafe,1,100", "norte alto,Te,1,100"])
        self.assertEqual(ventas[0].region, "norte alto")
        self.assertEqual(ventas[0].region_original, "Norte   Alto")
        self.assertEqual(ventas[0].producto, "Cafe")
        self.assertEqual(ventas[1].region, "norte alto")
        self.assertEqual(ventas[1].region_original, "norte alto")

    def test_producto_conserva_mayusculas_y_espacios_internos(self):
        ventas = cargar_ventas(["norte,  Cafe  Molido ,1,100"])
        self.assertEqual(ventas[0].producto, "Cafe  Molido")

    def test_acepta_generador_y_lista_vacia(self):
        self.assertEqual(cargar_ventas([]), [])
        self.assertEqual(cargar_ventas(["", "  "]), [])
        generador = (linea for linea in ["norte,Cafe,1,100", "sur,Te,2,50"])
        self.assertEqual(len(cargar_ventas(generador)), 2)

    def test_campos_y_vacios_invalidos(self):
        casos = [
            "norte,Cafe,1",
            "norte,Cafe,1,100,extra",
            ",Cafe,1,100",
            "norte,,1,100",
            "norte,Cafe,1,",
        ]
        for linea in casos:
            with self.subTest(linea=linea):
                with self.assertRaises(ErrorInforme):
                    cargar_ventas([linea])

    def test_unidades_invalidas(self):
        for valor in ["0", "-1", "+1", "1.5", "abc", "10000", "", "1 0"]:
            with self.subTest(valor=valor):
                with self.assertRaises(ErrorInforme):
                    cargar_ventas([f"norte,Cafe,{valor},100"])

    def test_unidades_limites_validos(self):
        for valor, esperado in [("1", 1), ("9999", 9999), ("0001", 1)]:
            with self.subTest(valor=valor):
                ventas = cargar_ventas([f"norte,Cafe,{valor},100"])
                self.assertEqual(ventas[0].unidades, esperado)

    def test_precio_invalido(self):
        for valor in ["-1", "+1", "1.0", "abc", "100000000", ""]:
            with self.subTest(valor=valor):
                with self.assertRaises(ErrorInforme):
                    cargar_ventas([f"norte,Cafe,1,{valor}"])

    def test_precio_limites_validos(self):
        for valor, esperado in [("0", 0), ("99999999", 99999999), ("00050", 50)]:
            with self.subTest(valor=valor):
                ventas = cargar_ventas([f"norte,Cafe,1,{valor}"])
                self.assertEqual(ventas[0].precio_centavos, esperado)

    def test_tipo_exacto_de_excepcion_y_linea(self):
        with self.assertRaises(ErrorInforme) as ctx:
            cargar_ventas(["", "norte,Cafe,1,100", "sur,Te,0,80"])
        self.assertIs(type(ctx.exception), ErrorInforme)
        self.assertEqual(ctx.exception.linea, 3)

    def test_linea_invalida_por_formato_reporta_su_numero(self):
        with self.assertRaises(ErrorInforme) as ctx:
            cargar_ventas(["norte,Cafe,1,100", "", "sur,Te,1"])
        self.assertEqual(ctx.exception.linea, 3)


class TestResumenOculto(unittest.TestCase):
    def test_resumen_forma_exacta_y_orden(self):
        ventas = cargar_ventas([
            "sur,Te,1,80",
            "norte,Cafe,2,150",
            "norte,Aceite,1,50",
            "norte,Cafe,1,100",
            "  Norte ,cafe,1,10",
        ])
        self.assertEqual(resumir_por_region(ventas), {
            "norte": {"unidades": 5, "total_centavos": 460, "productos": ["Aceite", "Cafe", "cafe"]},
            "sur": {"unidades": 1, "total_centavos": 80, "productos": ["Te"]},
        })

    def test_resumen_vacio_y_formato_vacio(self):
        self.assertEqual(resumir_por_region([]), {})
        self.assertEqual(formatear_informe({}), "")

    def test_formatear_devuelve_texto_exacto_sin_salto_final(self):
        resumen = {
            "sur": {"unidades": 2, "total_centavos": 100, "productos": ["Te"]},
            "norte": {"unidades": 5, "total_centavos": 460, "productos": ["Aceite", "Cafe", "cafe"]},
        }
        texto = formatear_informe(resumen)
        self.assertIs(type(texto), str)
        esperado = (
            "region|unidades|total_centavos|productos\n"
            "norte|5|460|Aceite;Cafe;cafe\n"
            "sur|2|100|Te"
        )
        self.assertEqual(texto, esperado)
        self.assertFalse(texto.endswith("\n"))

    def test_formatear_no_muta_el_resumen(self):
        resumen = {"norte": {"unidades": 1, "total_centavos": 100, "productos": ["Cafe"]}}
        copia = {"norte": {"unidades": 1, "total_centavos": 100, "productos": ["Cafe"]}}
        self.assertEqual(formatear_informe(resumen), formatear_informe(resumen))
        self.assertEqual(resumen, copia)
