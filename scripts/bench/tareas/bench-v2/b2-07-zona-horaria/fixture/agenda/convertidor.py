from datetime import timedelta


def a_utc(fecha_hora, offset_horas):
    return fecha_hora + timedelta(hours=offset_horas)


def desde_utc(fecha_utc, offset_horas):
    return fecha_utc - timedelta(hours=offset_horas)
