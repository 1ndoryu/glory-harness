from datetime import date, timedelta

def parsear_rango(texto):
    inicio, fin = texto.split("..")
    a = date.fromisoformat(inicio)
    b = date.fromisoformat(fin)
    dias = []
    actual = a
    while actual < b:
        dias.append(actual.isoformat())
        actual += timedelta(days=1)
    return dias
