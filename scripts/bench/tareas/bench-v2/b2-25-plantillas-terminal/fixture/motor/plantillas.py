def renderizar(plantilla, contexto):
    salida = plantilla
    for clave, valor in contexto.items():
        salida = salida.replace("{{" + clave + "}}", str(valor))
    return salida
