use super::{aplicar_delta_chat, aplicar_delta_razonamiento, tokens_cacheados, BuferSse};
use crate::error::Error;

#[test]
fn tokens_cacheados_lee_openai_deepseek_y_responses() {
    let openai = serde_json::json!({
        "prompt_tokens": 6041,
        "prompt_tokens_details": {"cached_tokens": 5888}
    });
    assert_eq!(tokens_cacheados(&openai), 5888);
    let deepseek = serde_json::json!({"prompt_tokens": 100, "prompt_cache_hit_tokens": 64});
    assert_eq!(tokens_cacheados(&deepseek), 64);
    let responses = serde_json::json!({
        "input_tokens": 100,
        "input_tokens_details": {"cached_tokens": 80}
    });
    assert_eq!(tokens_cacheados(&responses), 80);
    let anthropic = serde_json::json!({"cache_read_input_tokens": 32});
    assert_eq!(tokens_cacheados(&anthropic), 32);
}

#[test]
fn tokens_cacheados_sin_dato_es_cero() {
    assert_eq!(tokens_cacheados(&serde_json::json!({"prompt_tokens": 10})), 0);
}

/// [20-09-2026] El terminal de Responses llega partido entre chunks: el
/// búfer debe reensamblarlo o `usage` se pierde (footer 0/0).
#[test]
fn bufer_reensambla_evento_partido_entre_chunks() {
    let mut bufer = BuferSse::nuevo();
    let mitad = bufer.eventos("data: {\"type\":\"response.comp", false);
    assert!(mitad.is_empty(), "el fragmento no debe emitir nada");
    let eventos = bufer.eventos("leted\",\"response\":{\"usage\":{}}}\n", false);
    assert_eq!(eventos.len(), 1);
    assert_eq!(
        eventos[0].get("type").and_then(|v| v.as_str()),
        Some("response.completed")
    );
}

/// Con `fin` el resto sin `\n` también se parsea (cierre sin salto).
#[test]
fn bufer_vacia_resto_al_cerrar() {
    let mut bufer = BuferSse::nuevo();
    assert!(bufer.eventos("data: {\"type\":\"x\"}", false).is_empty());
    let eventos = bufer.eventos("", true);
    assert_eq!(eventos.len(), 1);
}

#[test]
fn razonamiento_puede_cancelar_stream() {
    let delta = serde_json::json!({"reasoning_content": "pensando"});
    let mut contenido = String::new();
    let mut razonamiento = String::new();
    let mut tool_calls = Vec::new();
    let mut on_token = |_: &str| true;
    let mut on_razonamiento = |_: &str| false;
    let resultado = aplicar_delta_chat(
        &delta,
        &mut contenido,
        &mut razonamiento,
        &mut tool_calls,
        &mut on_token,
        &mut on_razonamiento,
    );
    assert!(matches!(resultado, Err(Error::Cancelado)));
    assert_eq!(razonamiento, "pensando");
}

#[test]
fn razonamiento_responses_puede_cancelar_stream() {
    let evento = serde_json::json!({"delta": "pensando"});
    let mut razonamiento = String::new();
    let mut on_razonamiento = |_: &str| false;
    let resultado = aplicar_delta_razonamiento(
        &evento,
        &mut razonamiento,
        &mut on_razonamiento,
    );
    assert!(matches!(resultado, Err(Error::Cancelado)));
    assert_eq!(razonamiento, "pensando");
}
