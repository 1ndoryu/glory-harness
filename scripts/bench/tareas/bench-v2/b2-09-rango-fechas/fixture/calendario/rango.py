from datetime import date

from .fechas import parsear_fecha


def parsear_rango(texto):
    if '..' in texto:
        inicio, fin = texto.split('..')
        return parsear_fecha(inicio), parsear_fecha(fin)
    if len(texto) == 7:
        anio, mes = map(int, texto.split('-'))
        return date(anio, mes, 1), date(anio, mes, 28)
    fecha = parsear_fecha(texto)
    return fecha, fecha
