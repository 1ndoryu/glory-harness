def listar_solapes(citas):
    """Devuelve pares (i, j) de citas que se solapan.

    Contrato completo en docs/contrato.md.
    """
    lista = list(citas)
    solapes = []
    for i in range(len(lista)):
        for j in range(i + 1, len(lista)):
            a, b = lista[i], lista[j]
            if a.fecha != b.fecha:
                continue
            if a.inicio <= b.fin and b.inicio <= a.fin:
                solapes.append((i, j))
    return solapes
