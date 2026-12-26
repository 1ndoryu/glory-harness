from .auditoria import registrar
from .modelo import Factura


class ServicioFacturacion:
    def __init__(self, repositorio, pasarela):
        self.repositorio = repositorio
        self.pasarela = pasarela

    def crear(self, factura_id, cliente, monto_centavos):
        if self.repositorio.existe(factura_id):
            raise ValueError(f'factura duplicada: {factura_id}')
        factura = Factura(factura_id, cliente, monto_centavos)
        self.repositorio.guardar(factura)
        self.pasarela.cobrar(factura_id, monto_centavos)
        registrar('factura_creada', factura_id, monto=monto_centavos)
        return factura

    def reintentar(self, factura_id):
        factura = self.repositorio.obtener(factura_id)
        if factura is None:
            raise KeyError(factura_id)
        if factura.estado == 'pagada':
            return factura
        self.pasarela.cobrar(factura_id, factura.monto_centavos)
        pagada = factura.con_estado('pagada')
        self.repositorio.guardar(pagada)
        registrar('factura_pagada', factura_id, monto=factura.monto_centavos)
        return pagada
