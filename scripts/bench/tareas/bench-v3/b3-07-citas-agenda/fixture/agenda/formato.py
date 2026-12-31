def formatear_agenda(citas):
    """Devuelve la agenda como una sola cadena de texto.

    Contrato completo en docs/contrato.md.
    """
    lista = sorted(citas, key=lambda cita: (cita.fecha, cita.inicio))
    lineas = []
    for cita in lista:
        inicio = f"{cita.inicio // 60}:{cita.inicio % 60:02d}"
        fin = f"{cita.fin // 60}:{cita.fin % 60:02d}"
        lineas.append(f"{cita.fecha}|{cita.sala}|{inicio}-{fin}|{cita.titulo}")
    return "\n".join(lineas) + ("\n" if lineas else "")
