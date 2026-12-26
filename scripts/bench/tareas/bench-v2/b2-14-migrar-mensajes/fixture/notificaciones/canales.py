CANALES = ('email', 'sms', 'push')
ENVIADOS = []


def enviar_canal(canal, destinatario, asunto, cuerpo):
    registro = {
        'canal': canal,
        'destinatario': destinatario,
        'asunto': asunto,
        'cuerpo': cuerpo,
    }
    ENVIADOS.append(registro)
    return dict(registro)


def limpiar():
    ENVIADOS.clear()
