from .descuentos import aplicar_descuento
from .lineas import importe_linea


def calcular_total(lineas, descuento=0, moneda='EUR'):
    total = sum((importe_linea(l['cantidad'], l['precio_unitario']) for l in lineas), 0)
    total = aplicar_descuento(total, descuento)
    return round(total, 2)
