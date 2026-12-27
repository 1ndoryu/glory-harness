class Repositorio:
    def __init__(self):
        self.suscripciones = {}

    def guardar(self, suscripcion):
        self.suscripciones[suscripcion.id] = suscripcion

    def obtener(self, suscripcion_id):
        return self.suscripciones.get(suscripcion_id)
