from .numeros import a_decimal, redondear


def precio_con_iva(precio, iva):
    return redondear(a_decimal(precio) * (1 + a_decimal(iva)))
