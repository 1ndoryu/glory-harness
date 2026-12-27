class Pasarela:
    def __init__(self):
        self.cargos = []

    def cobrar(self, suscripcion_id, monto):
        self.cargos.append({"suscripcion_id": suscripcion_id, "monto": monto})
        return monto

    def listar(self):
        return list(self.cargos)
