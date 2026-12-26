REGISTROS = []


def registrar(evento, **datos):
    registro = {'evento': evento}
    registro.update(datos)
    REGISTROS.append(registro)
    return registro


def listar():
    return list(REGISTROS)


def limpiar():
    REGISTROS.clear()
