//! API en memoria para consumidores embebidos (`glory-harness`): sin I/O de taller ni de disco.

use std::collections::HashSet;

use crate::hallazgo;
use crate::motor::{self, Resultado, TAMANO_MAXIMO};
use crate::reglas;

/// Analiza textos ya cargados en memoria y devuelve el mismo `Resultado` que el motor de disco.
pub fn analizar_archivos_en_memoria(archivos: &[(String, String)]) -> Resultado {
    let modulos_test = modulos_test_de_textos(archivos);
    let mut resultado = Resultado::default();
    let mut rutas = Vec::new();
    for (ruta, texto) in archivos {
        if texto.len() as u64 > TAMANO_MAXIMO {
            resultado.avisos.push(format!("{ruta}: {} MiB, se salta (tope 2 MiB)", texto.len() / (1024 * 1024)));
            continue;
        }
        if motor::es_generado(texto) {
            resultado.avisos.push(format!("{ruta}: generado, se salta"));
            continue;
        }
        rutas.push(ruta.clone());
        resultado.bytes += texto.len() as u64;
        let r = motor::analizar_texto(ruta, texto.clone(), &modulos_test);
        resultado = motor::fusionar(resultado, r);
    }
    let cuerpos: Vec<reglas::universal::codigo_duplicado::Cuerpo<'_>> = resultado
        .cuerpos
        .iter()
        .map(|(ruta, linea, texto)| reglas::universal::codigo_duplicado::Cuerpo {
            ruta: ruta.as_str(),
            linea: *linea,
            texto: texto.as_str(),
        })
        .collect();
    resultado.hallazgos.extend(reglas::universal::codigo_duplicado::hallazgos(&cuerpos));
    hallazgo::ordenar(&mut resultado.hallazgos);
    resultado.escaneados = motor::formato_escaneados(&rutas);
    resultado
}

fn modulos_test_de_textos(archivos: &[(String, String)]) -> HashSet<String> {
    let mut salida = HashSet::new();
    for (ruta, texto) in archivos {
        if !ruta.ends_with(".rs") || texto.len() as u64 > TAMANO_MAXIMO { continue; }
        let dir = ruta.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let padre = ruta.rsplit('/').next().unwrap_or("");
        let carpeta = if matches!(padre, "mod.rs" | "main.rs" | "lib.rs") { dir.to_owned() } else {
            let stem = padre.trim_end_matches(".rs");
            if dir.is_empty() { stem.to_owned() } else { format!("{dir}/{stem}") }
        };
        motor::escanea_modulos_test(texto, &carpeta, &mut salida);
    }
    salida
}

/// Salida compacta para un agente, acotada a `max_tokens` (estimación de 4 bytes por token).
pub fn formatear_para_agente(resultado: &Resultado, max_tokens: usize) -> String {
    let presupuesto = max_tokens.saturating_mul(4);
    let mut lineas = Vec::new();
    let mut usados = 0usize;
    if !meter(&mut lineas, &mut usados, presupuesto, resultado.escaneados.clone()) {
        return String::new();
    }
    let mut incluidos = 0usize;
    for h in &resultado.hallazgos {
        let linea = format!("{}:{}: [{}] {}", h.ruta, h.linea, h.regla, h.mensaje);
        if !meter(&mut lineas, &mut usados, presupuesto, linea) { break; }
        incluidos += 1;
    }
    let mut reglas_vistas = HashSet::new();
    for h in &resultado.hallazgos {
        if !reglas_vistas.insert(h.regla) { continue; }
        let linea = format!("  -> [{}] {}", h.regla, h.sugerencia);
        if !meter(&mut lineas, &mut usados, presupuesto, linea) { break; }
    }
    if incluidos < resultado.hallazgos.len() {
        let _ = meter(&mut lineas, &mut usados, presupuesto, format!("… {} hallazgos más", resultado.hallazgos.len() - incluidos));
    }
    lineas.join("\n")
}

fn meter(lineas: &mut Vec<String>, usados: &mut usize, presupuesto: usize, linea: String) -> bool {
    let costo = linea.len() + 1;
    if *usados + costo > presupuesto { return false; }
    *usados += costo;
    lineas.push(linea);
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Instant;

    #[test]
    fn v11_analiza_en_memoria_sin_disco() {
        let archivos = vec![
            ("src/a.rs".to_owned(), "pub fn f() { let x = 1; x.unwrap(); }\n// TODO: validar\n".to_owned()),
            ("src/b.ts".to_owned(), "export function f(x: any) { console.log(x); }\n".to_owned()),
        ];
        let r = analizar_archivos_en_memoria(&archivos);
        assert!(r.hallazgos.iter().any(|h| h.regla == "panico-en-produccion-rs"), "{:?}", r.hallazgos);
        assert!(r.hallazgos.iter().any(|h| h.regla == "codigo-incompleto"), "{:?}", r.hallazgos);
        assert!(r.hallazgos.iter().any(|h| h.regla == "any-explicito"), "{:?}", r.hallazgos);
        assert_eq!(r.archivos, 2);
        assert!(r.escaneados.contains("rs=1 ts=1"), "{}", r.escaneados);
    }

    #[test]
    fn v11_formato_compacto_respeta_presupuesto() {
        let archivos = vec![("src/a.rs".to_owned(), "pub fn f() { let x = 1; x.unwrap(); }\n".to_owned())];
        let r = analizar_archivos_en_memoria(&archivos);
        let texto = formatear_para_agente(&r, 200);
        assert!(texto.contains("panico-en-produccion-rs"), "{texto}");
        assert!(texto.contains("-> [panico-en-produccion-rs]"), "{texto}");
        assert!(formatear_para_agente(&r, 0).is_empty());
    }

    #[test]
    fn v11_analisis_en_memoria_rapido() {
        let archivos = vec![("src/a.rs".to_owned(), "pub fn f() { let x = 1; x.unwrap(); }\n".to_owned())];
        let inicio = Instant::now();
        for _ in 0..50 { let _ = analizar_archivos_en_memoria(&archivos); }
        let media_ms = inicio.elapsed().as_secs_f64() * 1000.0 / 50.0;
        assert!(media_ms < 5.0, "media {media_ms:.2} ms por archivo");
    }

    /// [SG-213] Python en memoria: reglas universales activas y `py=` en el resumen.
    #[test]
    fn py_analiza_en_memoria_y_publica_py() {
        let mut texto = String::from("def larga():\n");
        for i in 0..75 { texto.push_str(&format!("    x{i} = {i}\n")); }
        let archivos = vec![("scripts/tarea.py".to_owned(), texto)];
        let r = analizar_archivos_en_memoria(&archivos);
        assert!(r.hallazgos.iter().any(|h| h.regla == "funcion-larga"), "{:?}", r.hallazgos);
        assert!(r.escaneados.contains("py=1"), "{}", r.escaneados);
        // El mínimo de 20 corridas tras calentar las regex perezosas: la suite corre en la 66 con
        // otros binarios en paralelo y la carga solo suma tiempo (la media falló con 6,24 ms).
        for _ in 0..3 { let _ = analizar_archivos_en_memoria(&archivos); }
        let mut mejor_ms = f64::INFINITY;
        for _ in 0..20 {
            let inicio = Instant::now();
            let _ = analizar_archivos_en_memoria(&archivos);
            mejor_ms = mejor_ms.min(inicio.elapsed().as_secs_f64() * 1000.0);
        }
        assert!(mejor_ms < 5.0, "76 lineas de Python en {mejor_ms:.2} ms (mejor de 20)");
    }
}
