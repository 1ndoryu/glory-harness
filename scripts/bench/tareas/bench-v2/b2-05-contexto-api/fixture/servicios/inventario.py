def precios_por_producto(inventario):
    return {producto: float(precio) for producto, precio in inventario.items()}
