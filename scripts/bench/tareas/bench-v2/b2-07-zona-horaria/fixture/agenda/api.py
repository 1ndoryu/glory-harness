from .recordatorios import proximos


def listar_proximos(eventos, ahora_utc, ventana_min=60):
    return [
        {
            'id': evento.id,
            'titulo': evento.titulo,
            'inicio_utc': evento.inicio_utc.isoformat(),
            'duracion_min': evento.duracion_min,
        }
        for evento in proximos(eventos, ahora_utc, ventana_min)
    ]
