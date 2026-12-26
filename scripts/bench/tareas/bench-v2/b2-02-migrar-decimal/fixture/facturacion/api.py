from .factura import calcular_total


def crear_factura(lineas, descuento=0, moneda='EUR'):
    total = calcular_total(lineas, descuento, moneda)
    return {'total': total, 'moneda': moneda}
