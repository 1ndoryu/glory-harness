EVENTOS = []


def registrar_conciliacion(conciliados, diferencias):
    registro = {'evento': 'conciliacion', 'conciliados': conciliados, 'diferencias': diferencias}
    EVENTOS.append(registro)
    return registro
