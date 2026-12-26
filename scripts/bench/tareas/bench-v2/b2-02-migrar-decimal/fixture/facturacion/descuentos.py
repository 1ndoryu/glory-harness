from .numeros import a_decimal, redondear


def aplicar_descuento(importe, porcentaje):
    return redondear(a_decimal(importe) * (1 - a_decimal(porcentaje) / 100))
