import json


def escribir_csv(filas):
    lineas = ['producto,cantidad,total']
    for fila in filas:
        lineas.append(f"{fila['producto']},{fila['cantidad']},{fila['total']:.2f}")
    return '\n'.join(lineas) + '\n'


def escribir_json(filas):
    return json.dumps(filas, ensure_ascii=False, sort_keys=True)
