from .render import renderizar

def enviar(tipo, datos):
    return {"tipo": tipo, "texto": renderizar(tipo, datos)}
