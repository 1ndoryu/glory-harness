def formatear_monto(centavos, moneda):
    signo = '-' if centavos < 0 else ''
    valor = abs(centavos)
    return f'{signo}{moneda} {valor // 100}.{valor % 100:02d}'


def formatear_fila(cliente, total_centavos, moneda):
    return f'{cliente}|{formatear_monto(total_centavos, moneda)}'
