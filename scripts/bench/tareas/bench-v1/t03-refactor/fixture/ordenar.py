def mayores(lista, umbral):
    resultado = []
    i = 0
    while i < len(lista):
        if lista[i] > umbral:
            resultado = resultado + [lista[i]]
        i = i + 1
    return resultado
