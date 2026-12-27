def cargar_config(datos):
    return {
        "host": datos.get("host", "localhost"),
        "puerto": int(datos.get("puerto", 8080)),
        "depuracion": bool(datos.get("depuracion", False)),
    }
