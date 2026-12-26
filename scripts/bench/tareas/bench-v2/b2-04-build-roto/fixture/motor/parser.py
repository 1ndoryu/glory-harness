def parsear_linea(linea):
    if not linea.strip():
        return None
    clave, valor = linea.split('=')
    return clave.strip(), valor.strip()
