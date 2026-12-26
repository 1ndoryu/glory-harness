/* [129A-2 F3] Verificación real de la lógica viva sin red: umbral de
 * tamaño, throttle temporal y rebuffer ante canal lleno (backpressure). */
use super::*;
use tokio::sync::mpsc;

#[tokio::test]
async fn envia_al_superar_umbral() {
    let (tx, mut rx) = mpsc::channel::<AgenteEvento>(16);
    let mut vivo = EmisorVivo::nuevo();
    vivo.empujar(&"a".repeat(300), &tx);
    assert_eq!(vivo.enviados, 300);
    match rx.recv().await {
        Some(AgenteEvento::Token { texto }) => assert_eq!(texto.len(), 300),
        otro => panic!("se esperaba Token, llegó {otro:?}"),
    }
}

#[tokio::test]
async fn acumula_y_envia_por_intervalo() {
    let (tx, mut rx) = mpsc::channel::<AgenteEvento>(16);
    let mut vivo = EmisorVivo::nuevo();
    vivo.empujar("hola", &tx);
    assert_eq!(vivo.enviados, 0, "fragmento pequeño: aún no debe emitir");
    assert!(rx.try_recv().is_err());
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    vivo.empujar(" mundo", &tx);
    match rx.recv().await {
        Some(AgenteEvento::Token { texto }) => assert_eq!(texto, "hola mundo"),
        otro => panic!("se esperaba Token acumulado, llegó {otro:?}"),
    }
    assert_eq!(vivo.enviados, 10);
}

#[tokio::test]
async fn reintenta_tras_canal_lleno_sin_perder_texto() {
    let (tx, mut rx) = mpsc::channel::<AgenteEvento>(1);
    tx.send(AgenteEvento::Token {
        texto: "ocupante".to_string(),
    })
    .await
    .expect("canal con hueco");
    let mut vivo = EmisorVivo::nuevo();
    vivo.empujar(&"y".repeat(300), &tx);
    assert_eq!(vivo.enviados, 0, "canal lleno: nada emitido");
    assert!(rx.recv().await.is_some(), "drena el ocupante");
    vivo.empujar("z", &tx);
    match rx.recv().await {
        Some(AgenteEvento::Token { texto }) => {
            assert_eq!(texto.len(), 301);
            assert!(texto.ends_with('z'));
        }
        otro => panic!("se esperaba Token reemitido, llegó {otro:?}"),
    }
    assert_eq!(vivo.enviados, 301);
}

#[test]
fn wrap_up_vacio_deja_aviso_de_limite() {
    assert_eq!(texto_cierre_wrap_up("   "), WRAP_UP_SIN_RESUMEN);
    assert_eq!(texto_cierre_wrap_up("HECHO: listo"), "HECHO: listo");
}
