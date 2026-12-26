from .errores import ErrorMetricas


def validar_ventas(ventas):
    try:
        if not ventas:
            return False
        for venta in ventas:
            if venta['cantidad'] <= 0:
                return False
        return True
    except Exception:
        return False
