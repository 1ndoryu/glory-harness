use std::collections::BTreeMap;

const IMPORTE_MAX: u32 = 999_999_999;

fn es_bisiesto(anio: u32) -> bool {
    anio % 4 == 0 && (anio % 100 != 0 || anio % 400 == 0)
}

fn fecha_valida(fecha: &str) -> bool {
    let bytes = fecha.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digitos = bytes
        .iter()
        .enumerate()
        .all(|(indice, byte)| indice == 4 || indice == 7 || byte.is_ascii_digit());
    if !digitos {
        return false;
    }
    let anio = fecha[0..4].parse::<u32>().unwrap_or(0);
    let mes = fecha[5..7].parse::<u32>().unwrap_or(0);
    let dia = fecha[8..10].parse::<u32>().unwrap_or(0);
    if !(2000..=2099).contains(&anio) || !(1..=12).contains(&mes) {
        return false;
    }
    let maximo = match mes {
        2 if es_bisiesto(anio) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=maximo).contains(&dia)
}

fn parsear_importe(texto: &str) -> Option<u32> {
    if texto.is_empty() || !texto.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let valor: u32 = texto.parse().ok()?;
    (valor <= IMPORTE_MAX).then_some(valor)
}

/// Carga filas como texto normalizado `[numero, fecha, estado, importe, cliente]`.
/// Devuelve `(linea, motivo)` con motivos `campos`, `numero`, `fecha`, `estado`,
/// `importe` o `cliente`. Versión antigua sin tipos; la API vigente es la de
/// `src/lib.rs`.
pub fn cargar(texto: &str) -> Result<Vec<Vec<String>>, (usize, &'static str)> {
    let mut filas = Vec::new();
    for (indice, cruda) in texto.lines().enumerate() {
        let numero = indice + 1;
        let linea = cruda.trim();
        if linea.is_empty() {
            continue;
        }
        let campos: Vec<&str> = linea.split('|').map(str::trim).collect();
        if campos.len() != 5 {
            return Err((numero, "campos"));
        }
        if campos[0].is_empty() {
            return Err((numero, "numero"));
        }
        if !fecha_valida(campos[1]) {
            return Err((numero, "fecha"));
        }
        let estado = campos[2].to_ascii_lowercase();
        if !matches!(estado.as_str(), "emitida" | "pagada" | "anulada") {
            return Err((numero, "estado"));
        }
        let importe = parsear_importe(campos[3]).ok_or((numero, "importe"))?;
        if campos[4].is_empty() {
            return Err((numero, "cliente"));
        }
        filas.push(vec![
            campos[0].to_string(),
            campos[1].to_string(),
            estado,
            importe.to_string(),
            campos[4].to_string(),
        ]);
    }
    Ok(filas)
}

/// Suma total y por cliente (solo filas no anuladas), ordenado por cliente.
pub fn resumir(filas: &[Vec<String>]) -> (u32, Vec<(String, u32)>) {
    let mut total: u32 = 0;
    let mut por_cliente: BTreeMap<&str, u32> = BTreeMap::new();
    for fila in filas {
        if fila.len() != 5 || fila[2] == "anulada" {
            continue;
        }
        let importe = fila[3].parse::<u32>().unwrap_or(0);
        total += importe;
        *por_cliente.entry(fila[4].as_str()).or_insert(0) += importe;
    }
    let lista = por_cliente
        .into_iter()
        .map(|(cliente, suma)| (cliente.to_string(), suma))
        .collect();
    (total, lista)
}

/// Formatea total y por cliente como `TOTAL|...` (vacío si no hay clientes).
pub fn formatear(total: u32, por_cliente: &[(String, u32)]) -> String {
    if por_cliente.is_empty() {
        return String::new();
    }
    let mut lineas = Vec::with_capacity(por_cliente.len() + 1);
    lineas.push(format!("TOTAL|{total}"));
    for (cliente, suma) in por_cliente {
        lineas.push(format!("{cliente}|{suma}"));
    }
    lineas.join("\n")
}
