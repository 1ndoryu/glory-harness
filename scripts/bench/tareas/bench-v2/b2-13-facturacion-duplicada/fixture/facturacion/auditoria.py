REGISTROS = []


def registrar(evento, factura_id, **datos):
    registro = {'evento': evento, 'factura_id': factura_id}
    registro.update(datos)
    REGISTROS.append(registro)
    return registro


def listar():
    return list(REGISTROS)


def limpiar():
    REGISTROS.clear()
