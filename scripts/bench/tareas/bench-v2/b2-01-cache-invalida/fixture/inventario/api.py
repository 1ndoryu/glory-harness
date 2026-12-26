def consultar_producto(servicio, tenant, producto_id):
    producto = servicio.obtener(tenant, producto_id)
    if producto is None:
        return {'encontrado': False}
    return {
        'encontrado': True,
        'id': producto.id,
        'tenant': producto.tenant,
        'nombre': producto.nombre,
        'precio': producto.precio,
        'version': producto.version,
    }


def actualizar_producto(servicio, tenant, producto_id, nombre=None, precio=None):
    producto = servicio.actualizar(tenant, producto_id, nombre=nombre, precio=precio)
    if producto is None:
        return {'encontrado': False}
    return consultar_producto(servicio, tenant, producto_id)
