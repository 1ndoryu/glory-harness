from .conciliacion import conciliar


def resumen_conciliacion(extracto, libro, tolerancia=0.01):
    resultado = conciliar(extracto, libro, tolerancia)
    return {
        'conciliados': len(resultado['conciliados']),
        'diferencias': len(resultado['diferencias']),
        'solo_extracto': len(resultado['solo_extracto']),
        'solo_libro': len(resultado['solo_libro']),
    }
