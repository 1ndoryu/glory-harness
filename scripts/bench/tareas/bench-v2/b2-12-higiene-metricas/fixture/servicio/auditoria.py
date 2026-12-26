EVENTOS = []


def registrar(evento, **datos):
    registro = {'evento': evento}
    registro.update(datos)
    EVENTOS.append(registro)
    return registro
