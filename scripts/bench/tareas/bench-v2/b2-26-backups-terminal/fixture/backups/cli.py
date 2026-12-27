from .servicio import crear_backup, listar_backups

def main(argv):
    if not argv:
        return 2
    if argv[0] == "crear" and len(argv) == 3:
        creados = crear_backup(argv[1], argv[2])
        print("creados:" + ",".join(creados))
        return 0
    if argv[0] == "listar" and len(argv) == 2:
        for nombre in listar_backups(argv[1]):
            print(nombre)
        return 0
    return 2
