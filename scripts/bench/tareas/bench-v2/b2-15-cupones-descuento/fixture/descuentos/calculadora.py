from .reglas import MAX_CUPONES


def calcular_descuento(subtotal_centavos, cupones):
    # TODO: implementar segun docs/reglas.md
    raise NotImplementedError('calcular_descuento pendiente')


def aplicar_cupon(subtotal_centavos, cupon):
    return calcular_descuento(subtotal_centavos, [cupon])
