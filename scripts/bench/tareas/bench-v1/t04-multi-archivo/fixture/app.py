from config import LIMITE_PAGINA


def paginar(items, pagina):
    inicio = pagina * LIMITE_PAGINA
    return items[inicio:inicio + LIMITE_PAGINA]
