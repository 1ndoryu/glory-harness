from datetime import timedelta


def proximos(eventos, ahora_utc, ventana_min=60):
    limite = ahora_utc + timedelta(minutes=ventana_min)
    return sorted(
        [evento for evento in eventos if ahora_utc <= evento.inicio_utc <= limite],
        key=lambda evento: evento.inicio_utc,
    )
