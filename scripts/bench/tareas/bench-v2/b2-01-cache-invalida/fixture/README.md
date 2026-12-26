# inventario

Paquete pequeño de inventario multi-tenant. `ServicioInventario` cachea
productos en memoria para evitar golpear el repositorio en cada lectura.

Los tests visibles cubren el camino feliz de un solo tenant.
