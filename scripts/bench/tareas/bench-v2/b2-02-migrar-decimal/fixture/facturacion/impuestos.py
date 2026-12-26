from .precios import precio_con_iva


def calcular_iva(precio, tipo):
    return precio_con_iva(precio, tipo)
