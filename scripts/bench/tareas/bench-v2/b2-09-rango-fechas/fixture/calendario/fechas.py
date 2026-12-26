from datetime import date


def parsear_fecha(texto):
    anio, mes, dia = map(int, texto.split('-'))
    return date(anio, mes, dia)
