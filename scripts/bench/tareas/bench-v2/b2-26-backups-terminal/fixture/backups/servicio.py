import os
import shutil

def crear_backup(origen, destino):
    os.makedirs(destino, exist_ok=True)
    copiados = []
    for nombre in os.listdir(origen):
        ruta = os.path.join(origen, nombre)
        if os.path.isfile(ruta):
            shutil.copy2(ruta, os.path.join(destino, nombre))
            copiados.append(nombre)
    return copiados

def listar_backups(destino):
    if not os.path.isdir(destino):
        return []
    return os.listdir(destino)
