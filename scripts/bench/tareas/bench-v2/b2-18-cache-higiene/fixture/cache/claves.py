from .errores import ErrorCache


def validar_clave(clave):
    if not isinstance(clave, str) or not clave.strip():
        raise ErrorCache('clave invalida')
    return clave


def validar_prefijo(prefijo):
    if not isinstance(prefijo, str) or not prefijo.strip():
        raise ErrorCache('prefijo invalido')
    return prefijo
