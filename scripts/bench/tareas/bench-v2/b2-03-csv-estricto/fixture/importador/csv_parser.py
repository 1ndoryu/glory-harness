def parsear_csv(texto):
    texto = texto.lstrip('\ufeff')
    filas = []
    for linea in texto.splitlines():
        if linea == '':
            continue
        filas.append(linea.split(','))
    return filas
