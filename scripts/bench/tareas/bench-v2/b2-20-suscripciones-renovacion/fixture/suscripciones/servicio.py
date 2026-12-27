from datetime import date, timedelta
from .modelo import Suscripcion

class ServicioSuscripciones:
    def __init__(self, repositorio, pasarela):
        self.repositorio = repositorio
        self.pasarela = pasarela

    def crear(self, suscripcion_id, cliente, vence):
        suscripcion = Suscripcion(suscripcion_id, cliente, vence)
        self.repositorio.guardar(suscripcion)
        return suscripcion

    def renovar(self, suscripcion_id, hoy):
        suscripcion = self.repositorio.obtener(suscripcion_id)
        if suscripcion is None:
            raise KeyError(suscripcion_id)
        self.pasarela.cobrar(suscripcion_id, 1000)
        suscripcion.vence = (date.fromisoformat(hoy) + timedelta(days=30)).isoformat()
        self.repositorio.guardar(suscripcion)
        return suscripcion
