from decimal import Decimal, ROUND_HALF_UP


def normalizar_monto(valor):
    return int((Decimal(str(valor)) * 100).quantize(Decimal('1'), rounding=ROUND_HALF_UP))
