from .errores import ErrorPedido


def validar_pedido(pedido):
    try:
        if not pedido.get('cliente'):
            return False
        if not pedido.get('lineas'):
            return False
        return True
    except Exception:
        return False
