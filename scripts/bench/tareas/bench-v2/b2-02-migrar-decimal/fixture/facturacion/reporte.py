from .api import crear_factura


def resumen_factura(lineas, descuento=0, moneda='EUR'):
    factura = crear_factura(lineas, descuento, moneda)
    return f"{factura['total']} {factura['moneda']}"
