class PasarelaCobro:
    def __init__(self):
        self._cobros = []

    def cobrar(self, factura_id, monto_centavos):
        self._cobros.append({'factura_id': factura_id, 'monto_centavos': monto_centavos})
        return monto_centavos

    def ya_cobrada(self, factura_id):
        return any(cobro['factura_id'] == factura_id for cobro in self._cobros)

    def listar(self):
        return list(self._cobros)
