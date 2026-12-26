from .canales import enviar_canal


class ServicioNotificaciones:
    def __init__(self, enviar=None):
        self._enviar = enviar or enviar_canal

    def enviar(self, canal, destinatario, asunto, cuerpo):
        return self._enviar(canal, destinatario, asunto, cuerpo)
