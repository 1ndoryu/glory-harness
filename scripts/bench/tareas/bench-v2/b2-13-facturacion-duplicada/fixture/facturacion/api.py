def crear_factura(servicio, factura_id, cliente, monto_centavos):
    return servicio.crear(factura_id, cliente, monto_centavos)


def reintentar_factura(servicio, factura_id):
    return servicio.reintentar(factura_id)
