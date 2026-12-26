from .calculadora import calcular_total
from .config import LIMITE
from .errores import ErrorFormato
from .parser import parsear_linea


def procesar(lineas):
    pares = []
    for linea in lineas:
        par = parsear_linea(linea)
        if par is None:
            continue
        try:
            cantidad = int(par[0])
            precio = int(par[1])
        except ValueError as exc:
            raise ErrorFormato(f'linea invalida: {linea!r}') from exc
        pares.append((cantidad, precio))
    if len(pares) > LIMITE:
        raise ErrorFormato(f'demasiadas lineas: {len(pares)} > {LIMITE}')
    return calcular_total(pares)
