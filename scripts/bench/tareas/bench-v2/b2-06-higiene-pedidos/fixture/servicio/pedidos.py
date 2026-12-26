from .auditoria import registrar
from .descuentos import calcular_descuento
from .errores import ErrorPedido
from .validacion import validar_pedido


def procesar_pedido(pedido, repositorio=None):
    raise NotImplementedError('procesar_pedido pendiente')
