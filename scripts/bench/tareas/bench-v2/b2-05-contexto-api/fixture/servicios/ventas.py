def agrupar_ventas(filas_ventas):
    cantidades = {}
    for fila in filas_ventas:
        producto = fila['producto']
        cantidades[producto] = cantidades.get(producto, 0) + int(fila['cantidad'])
    return cantidades
