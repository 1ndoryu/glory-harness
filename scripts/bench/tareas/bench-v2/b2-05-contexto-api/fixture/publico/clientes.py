from .contrato import crear_cliente


def listar_clientes(nombres):
    return [crear_cliente(n) for n in nombres]
