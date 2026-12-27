def ventas_por_cliente(ventas):
    totales = {}
    for venta in ventas:
        cliente = venta["cliente"]
        totales[cliente] = totales.get(cliente, 0) + venta["monto"]
    return totales
