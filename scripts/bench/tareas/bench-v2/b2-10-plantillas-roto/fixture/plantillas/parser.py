from .config import MARCADOR


def parsear(plantilla):
    partes = plantilla.split(MARCADOR)
    tokens = [('texto', partes[0])]
    for parte in partes[1:]:
        nombre, _, resto = parte.partition('}}')
        tokens.append(('var', nombre.strip(), None))
        if resto:
            tokens.append(('texto', resto))
    return tokens
