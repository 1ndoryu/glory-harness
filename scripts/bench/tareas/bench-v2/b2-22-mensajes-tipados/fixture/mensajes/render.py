def renderizar(tipo, datos):
    if tipo == "bienvenida":
        return f"Hola {datos['nombre']}, bienvenido"
    if tipo == "reset":
        return f"Restablece tu clave: {datos['enlace']}"
    raise ValueError("tipo desconocido")
