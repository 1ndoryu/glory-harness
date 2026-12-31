from .errores import ErrorAgenda
from .modelo import Cita

_DIAS = (31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31)


def _fecha_valida(fecha):
    if len(fecha) != 10 or fecha[4] != "-" or fecha[7] != "-":
        return False
    partes = fecha.split("-")
    if not all(parte.isdigit() for parte in partes):
        return False
    anio, mes, dia = int(partes[0]), int(partes[1]), int(partes[2])
    if not 2000 <= anio <= 2099 or not 1 <= mes <= 12:
        return False
    return 1 <= dia <= _DIAS[mes - 1]


def cargar_citas(lineas):
    """Convierte líneas `fecha|hora|duracion|sala|titulo` en Cita.

    Contrato completo en docs/contrato.md.
    """
    citas = []
    utiles = [linea.strip() for linea in lineas if linea.strip()]
    for numero, linea in enumerate(utiles, start=1):
        campos = [campo.strip() for campo in linea.split("|")]
        if len(campos) != 5:
            raise ErrorAgenda(numero, "campos")
        fecha, hora, duracion, sala, titulo = campos
        if not _fecha_valida(fecha):
            raise ErrorAgenda(numero, "fecha")
        hh, mm = hora.split(":")
        if len(hora) != 5 or not hh.isdigit() or not mm.isdigit():
            raise ErrorAgenda(numero, "hora")
        inicio = int(hh) * 60 + int(mm)
        if not duracion.isdigit():
            raise ErrorAgenda(numero, "duracion")
        minutos = int(duracion)
        if not sala:
            raise ErrorAgenda(numero, "sala")
        if not titulo:
            raise ErrorAgenda(numero, "titulo")
        citas.append(Cita(fecha, inicio, inicio + minutos, sala, titulo))
    return citas
