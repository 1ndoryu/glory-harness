OFFSETS = {'bogota': -5, 'madrid': 1, 'utc': 0}


def offset_de(nombre):
    if nombre not in OFFSETS:
        raise ValueError(f'zona desconocida: {nombre}')
    return OFFSETS[nombre]
