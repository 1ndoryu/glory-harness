//! Pruebas del servicio LLM (movidas de `mod.rs` para bajar el archivo de
//! 450 líneas efectivas; mismo `use super::*` que el módulo padre).

use super::*;
use crate::llm::modelo::parsear_tool_calls;

#[test]
fn parsear_tool_calls_descarta_malformadas_y_sintetiza_id() {
    // tool_call completa con id y nombre.
    let completa = serde_json::json!({
        "id": "call_abc",
        "type": "function",
        "function": { "name": "crear_tarea", "arguments": "{\"texto\":\"x\"}" }
    });
    // tool_call sin id (Laguna S 2.1 free): se sintetiza id.
    let sin_id = serde_json::json!({
        "type": "function",
        "function": { "name": "crear_tarea", "arguments": "{\"texto\":\"y\"}" }
    });
    // tool_call sin nombre (malformada): se descarta.
    let sin_nombre = serde_json::json!({
        "id": "call_xyz",
        "type": "function",
        "function": { "name": "", "arguments": "{}" }
    });
    let resultado = parsear_tool_calls(vec![completa, sin_id, sin_nombre]);
    assert_eq!(resultado.len(), 2, "la malformada sin nombre se descarta");
    assert_eq!(resultado[0].id, "call_abc");
    assert_eq!(resultado[0].nombre, "crear_tarea");
    assert_eq!(resultado[1].nombre, "crear_tarea");
    assert!(
        !resultado[1].id.is_empty(),
        "el id faltante se sintetiza (no vacío)"
    );
    assert_ne!(resultado[1].id, resultado[0].id, "ids sintetizados únicos");
}

#[test]
fn parsear_tool_calls_argumentos_invalidos_son_objeto_vacio() {
    let con_args_rotos = serde_json::json!({
        "id": "call_1",
        "function": { "name": "buscar", "arguments": "no-json" }
    });
    let resultado = parsear_tool_calls(vec![con_args_rotos]);
    assert_eq!(resultado.len(), 1);
    assert_eq!(resultado[0].argumentos, serde_json::json!({}));
}

#[test]
fn catalogo_proveedores_expone_allowlist_sin_duplicar_tabla() {
    // 039A-1 F4: la UI lista proveedores/modelos reales desde el núcleo.
    let catalogo = catalogo_proveedores();
    assert!(!catalogo.is_empty(), "el catálogo no está vacío");
    let ids: Vec<&str> = catalogo.iter().map(|(id, _)| *id).collect();
    for esperado in ["groq", "deepseek", "commandcode", "cerebras", "opencode-go", "sybil", "vllm-sr"] {
        assert!(ids.contains(&esperado), "falta proveedor {esperado}");
    }
    assert!(!ids.contains(&"glory"), "gloryapi no es proveedor de glory-harness");
    for (id, modelos) in &catalogo {
        // [26-12-2026] cerebras sin modelos anunciados (sonda: 404/402); el
        // proveedor y su plomería permanecen en el catálogo.
        assert!(
            !modelos.is_empty() || *id == "cerebras",
            "el proveedor {id} no tiene modelos"
        );
    }
}

#[test]
fn es_error_transitorio_distingue_5xx_y_429_de_permanentes() {
    // "503 Service Unavailable" (Display de reqwest incluye la razón).
    let t503 = Error::Proveedor {
        detalle: "commandcode 503 Service Unavailable: overloaded".into(),
        causa: None,
    };
    assert!(es_error_transitorio(&t503));
    let t500 = Error::Proveedor {
        detalle: "groq 500 Internal Server Error: x".into(),
        causa: None,
    };
    assert!(es_error_transitorio(&t500));
    let t429 = Error::Proveedor {
        detalle: "groq 429 Too Many Requests: limit".into(),
        causa: None,
    };
    assert!(es_error_transitorio(&t429));
    // Red / stream.
    let red = Error::Proveedor {
        detalle: "Error de red: timeout".into(),
        causa: None,
    };
    assert!(es_error_transitorio(&red));
    let stream = Error::Proveedor {
        detalle: "Error leyendo el stream del proveedor: eof".into(),
        causa: None,
    };
    assert!(es_error_transitorio(&stream));
    // Permanentes: 4xx de auth/billing/schema y errores sin status.
    let p400 = Error::Proveedor {
        detalle: "commandcode 400 Bad Request: tool_call_id".into(),
        causa: None,
    };
    assert!(!es_error_transitorio(&p400));
    let p403 = Error::Proveedor {
        detalle: "groq 403 Forbidden: Forbidden".into(),
        causa: None,
    };
    assert!(!es_error_transitorio(&p403));
    let p402 = Error::Proveedor {
        detalle: "cerebras 402 Payment Required: x".into(),
        causa: None,
    };
    assert!(!es_error_transitorio(&p402));
    let sin_status = Error::Proveedor {
        detalle: "No se pudo contactar un modelo IA disponible".into(),
        causa: None,
    };
    assert!(!es_error_transitorio(&sin_status));
}

#[test]
fn validar_mensajes_conserva_par_assistant_tool_calls_y_tool() {
    let mensajes = vec![
        AiMessage::texto("system", "sistema"),
        AiMessage::texto("user", "crea una tarea"),
        AiMessage {
            role: "assistant".into(),
            content: serde_json::Value::Null,
            tool_calls: Some(vec![AiToolCall {
                id: "call_1".into(),
                nombre: "crear_tarea".into(),
                argumentos: serde_json::json!({"texto": "x"}),
            }]),
            tool_call_id: None,
            reasoning_content: None,
        },
        AiMessage {
            role: "tool".into(),
            content: serde_json::Value::String("ok".into()),
            tool_calls: None,
            tool_call_id: Some("call_1".into()),
            reasoning_content: None,
        },
        AiMessage::texto("user", "termina"),
    ];
    let result = validar_mensajes(mensajes).expect("debe validar");
    // assistant(tool_calls) + tool se conservan, en orden.
    let idx_assistant = result.iter().position(|m| m.role == "assistant").unwrap();
    let idx_tool = result.iter().position(|m| m.role == "tool").unwrap();
    assert!(idx_assistant < idx_tool, "assistant precede a tool");
    let tool = &result[idx_tool];
    assert_eq!(tool.tool_call_id.as_deref(), Some("call_1"));
}

#[test]
fn validar_mensajes_elimina_tool_huerfano_y_repara_id_vacio() {
    // tool huérfano (sin assistant previo con tool_calls): se descarta.
    let huerfano = vec![
        AiMessage::texto("user", "hola"),
        AiMessage {
            role: "tool".into(),
            content: serde_json::Value::String("residuo".into()),
            tool_calls: None,
            tool_call_id: Some("call_99".into()),
            reasoning_content: None,
        },
    ];
    let result = validar_mensajes(huerfano).expect("debe validar");
    assert!(
        !result.iter().any(|m| m.role == "tool"),
        "tool huérfano se elimina"
    );

    // tool con id vacío precedido por assistant con tool_calls: se repara.
    let reparar = vec![
        AiMessage::texto("user", "haz algo"),
        AiMessage {
            role: "assistant".into(),
            content: serde_json::Value::Null,
            tool_calls: Some(vec![AiToolCall {
                id: "call_7".into(),
                nombre: "crear_tarea".into(),
                argumentos: serde_json::json!({}),
            }]),
            tool_call_id: None,
            reasoning_content: None,
        },
        AiMessage {
            role: "tool".into(),
            content: serde_json::Value::String("hecho".into()),
            tool_calls: None,
            tool_call_id: Some(String::new()),
            reasoning_content: None,
        },
    ];
    let result = validar_mensajes(reparar).expect("debe validar");
    let tool = result.iter().find(|m| m.role == "tool").unwrap();
    assert_eq!(tool.tool_call_id.as_deref(), Some("call_7"));
}

#[test]
fn circuito_abre_tras_fallos_y_cierra_con_acierto() {
    let servicio = LlmProviderService::new(LlavesProveedor::default());
    // Sin fallos: abierto = false.
    assert!(!servicio.proveedor_abierto("groq"));
    // 2 fallos: aún cerrado (umbral 3).
    servicio.registrar_fallo("groq");
    servicio.registrar_fallo("groq");
    assert!(!servicio.proveedor_abierto("groq"));
    // 3er fallo: abre.
    servicio.registrar_fallo("groq");
    assert!(servicio.proveedor_abierto("groq"));
    // Un acierto cierra y resetea.
    servicio.registrar_acierto("groq");
    assert!(!servicio.proveedor_abierto("groq"));
}

#[test]
fn circuitos_son_independientes_por_proveedor() {
    let servicio = LlmProviderService::new(LlavesProveedor::default());
    for _ in 0..3 {
        servicio.registrar_fallo("cerebras");
    }
    assert!(servicio.proveedor_abierto("cerebras"));
    assert!(!servicio.proveedor_abierto("groq"));
}

/// gloryapi está retirado: `glory` no es proveedor ni tiene URL local.
#[test]
fn glory_no_es_proveedor_ni_tiene_url_local() {
    use crate::llm::modelo::url_proveedor;
    assert_eq!(url_proveedor("glory"), "");
    let candidatos = resolver_candidatos("glory", "commandcode");
    assert_eq!(candidatos[0], ("opencode-go", "hy4-flash"));
    assert!(candidatos.iter().all(|(p, _)| *p != "glory"));
}

#[test]
fn candidato_invalido_cae_a_la_cadena() {
    let candidatos = resolver_candidatos("groq", "modelo-inexistente");
    assert_eq!(candidatos[0], ("opencode-go", "hy4-flash"));
}

#[test]
fn hy4_flash_es_candidato_valido_de_opencode_go() {
    let candidatos = resolver_candidatos("opencode-go", "hy4-flash");
    assert_eq!(candidatos[0], ("opencode-go", "hy4-flash"));
}

/* [20-09-2026] Dialecto Responses (muse-spark en OpenCode Go): otro
 * endpoint que el chat; el resto de modelos Go sigue en chat. */
#[test]
fn vllm_sr_resuelve_sus_modelos_y_usa_chat_completions() {
    use crate::llm::modelo::url_solicitud;
    // [01-01-2027] Proveedor vLLM-SR: allowlist con prefijo real y URL del gateway.
    for modelo in ["vllm-sr/mobius-1", "vllm-sr/mobius-1-flash"] {
        let candidatos = resolver_candidatos("vllm-sr", modelo);
        assert_eq!(candidatos[0], ("vllm-sr", modelo));
        assert_eq!(
            url_solicitud("vllm-sr", modelo),
            "https://app.vllm-sr.ai/v1/chat/completions"
        );
    }
    // Modelo fuera del allowlist: cae a la cadena de respaldo como cualquier otro.
    assert_eq!(
        resolver_candidatos("vllm-sr", "modelo-ajeno")[0],
        ("opencode-go", "hy4-flash")
    );
}

#[test]
fn vllm_sr_no_manda_reasoning_effort_ni_reasoning_content() {
    use crate::llm::red::construir_cuerpo_stream;
    let mut mensaje = AiMessage::texto("assistant", "hola");
    mensaje.reasoning_content = Some("pensamiento".into());
    let opciones = AiChatOptions {
        temperature: 0.2,
        reasoning_effort: Some("none".into()),
        sesion_externa: None,
    };
    let body = construir_cuerpo_stream(
        "vllm-sr",
        "vllm-sr/mobius-1-flash",
        &[mensaje],
        &opciones,
        &[],
    );
    assert!(body.get("reasoning_effort").is_none(), "vllm-sr no declara effort");
    assert!(body["messages"][0].get("reasoning_content").is_none());
    assert!(body.get("max_tokens").is_none(), "sin max_tokens");
}

#[test]
fn dialecto_responses_solo_muse_spark_de_opencode_go() {
    use crate::llm::modelo::{es_dialecto_responses, url_solicitud};
    use crate::llm::modelo::RESPONSES_API_URL;
    assert!(es_dialecto_responses(
        "opencode-go",
        "muse-spark-1.3-contributor"
    ));
    assert!(!es_dialecto_responses("opencode-go", "gpt-5-nano"));
    assert!(!es_dialecto_responses("commandcode", "poolside/laguna-s-2.1-free"));
    assert_eq!(
        url_solicitud("opencode-go", "muse-spark-1.3-contributor"),
        RESPONSES_API_URL
    );
    assert!(url_solicitud("opencode-go", "gpt-5-nano").contains("chat/completions"));
}

/* [UNK F4] Override GLORY_URL_<PROVEEDOR>: URL completa (HTTP plano hacia relay) para
 * invitados sin red directa; sin env manda la URL fija del proveedor. */
#[test]
fn override_glory_url_sustituye_la_url_fija() {
    use crate::llm::modelo::url_solicitud;
    std::env::set_var("GLORY_URL_DEEPSEEK", "http://llm.local/deepseek/chat/completions");
    let url = url_solicitud("deepseek", "deepseek-v4-flash");
    std::env::remove_var("GLORY_URL_DEEPSEEK");
    assert_eq!(url, "http://llm.local/deepseek/chat/completions");
    assert_eq!(
        url_solicitud("deepseek", "deepseek-v4-flash"),
        "https://api.deepseek.com/chat/completions"
    );
}

/* [20-09-2026] Cuerpo Responses: items `input` tipados, sin temperature
 * (los modelos de razonamiento la rechazan) y `reasoning.summary:auto`
 * para pensamiento visible en vivo. */
#[test]
fn cuerpo_responses_sin_temperature_con_summary_auto() {
    use crate::llm::red::construir_cuerpo_responses;
    let mensajes = vec![
        AiMessage::texto("system", "sé breve"),
        AiMessage::texto("user", "di ok"),
    ];
    let opciones = AiChatOptions {
        temperature: 0.2,
        reasoning_effort: Some("medium".into()),
        sesion_externa: None,
    };
    let body = construir_cuerpo_responses("muse-spark-1.3-contributor", &mensajes, &opciones, &[], true);
    assert_eq!(body["model"], "muse-spark-1.3-contributor");
    assert!(body.get("temperature").is_none(), "sin temperature");
    assert!(body.get("messages").is_none(), "sin messages");
    assert_eq!(body["reasoning"]["effort"], "medium");
    assert_eq!(body["reasoning"]["summary"], "auto");
    assert!(body.get("max_output_tokens").is_none(), "sin max_output_tokens");
    assert_eq!(body["stream"], true);
    let input = body["input"].as_array().expect("input es array");
    assert_eq!(input.len(), 2);
    assert_eq!(input[0]["type"], "message");
    assert_eq!(input[0]["role"], "system");
}

/* [20-09-2026] El historial con tool_calls viaja como items
 * `function_call` + `function_call_output` (Responses no acepta el
 * formato chat de `tool_calls` dentro del mensaje). */
#[test]
fn cuerpo_responses_mapea_tool_calls_a_items() {
    use crate::llm::red::construir_cuerpo_responses;
    let mut llamada = AiMessage::texto("assistant", "");
    llamada.tool_calls = Some(vec![crate::llm::AiToolCall {
        id: "call_1".into(),
        nombre: "buscar".into(),
        argumentos: serde_json::json!({"q": "x"}),
    }]);
    let mut resultado = AiMessage::texto("tool", "hecho");
    resultado.tool_call_id = Some("call_1".into());
    let opciones = AiChatOptions {
        temperature: 0.2,
        reasoning_effort: None,
        sesion_externa: None,
    };
    let body = construir_cuerpo_responses(
        "muse-spark-1.3-contributor",
        &[llamada, resultado],
        &opciones,
        &[],
        false,
    );
    let input = body["input"].as_array().expect("input es array");
    assert_eq!(input.len(), 2);
    assert_eq!(input[0]["type"], "function_call");
    assert_eq!(input[0]["call_id"], "call_1");
    assert_eq!(input[0]["name"], "buscar");
    assert_eq!(input[1]["type"], "function_call_output");
    assert_eq!(input[1]["output"], "hecho");
}

#[test]
fn assistant_con_reasoning_content_lo_serializa_y_lo_omite_si_es_none() {
    let mut mensaje = AiMessage::texto("assistant", "");
    mensaje.tool_calls = Some(vec![AiToolCall {
        id: "call_1".into(),
        nombre: "file_read".into(),
        argumentos: serde_json::json!({"ruta": "a.txt"}),
    }]);
    mensaje.reasoning_content = Some("pensamiento previo".into());
    let valor = serde_json::to_value(&mensaje).expect("serializa");
    assert_eq!(valor["reasoning_content"], "pensamiento previo");
    assert_eq!(valor["tool_calls"][0]["id"], "call_1");

    let sin_razonamiento = serde_json::to_value(AiMessage::texto("user", "hola")).expect("serializa");
    assert!(sin_razonamiento.get("reasoning_content").is_none());
}

#[test]
fn cuerpo_stream_manda_reasoning_content_a_deepseek_y_opencode_go() {
    use crate::llm::red::construir_cuerpo_stream;
    let mut mensaje = AiMessage::texto("assistant", "");
    mensaje.tool_calls = Some(vec![AiToolCall {
        id: "call_1".into(),
        nombre: "file_read".into(),
        argumentos: serde_json::json!({}),
    }]);
    mensaje.reasoning_content = Some("pensamiento".into());
    let opciones = AiChatOptions {
        temperature: 0.2,
        reasoning_effort: None,
        sesion_externa: None,
    };
    let deepseek = construir_cuerpo_stream("deepseek", "deepseek-v4-flash", &[mensaje.clone()], &opciones, &[]);
    assert_eq!(deepseek["messages"][0]["reasoning_content"], "pensamiento");
    let opencode = construir_cuerpo_stream("opencode-go", "hy4-flash", &[mensaje.clone()], &opciones, &[]);
    assert_eq!(opencode["messages"][0]["reasoning_content"], "pensamiento");
    let groq = construir_cuerpo_stream("groq", "openai/gpt-oss-20b", &[mensaje], &opciones, &[]);
    assert!(groq["messages"][0].get("reasoning_content").is_none());
    assert!(deepseek.get("max_tokens").is_none(), "sin max_tokens");
    assert!(opencode.get("max_tokens").is_none(), "sin max_tokens");
    assert!(groq.get("max_completion_tokens").is_none(), "sin max_completion_tokens");
}

#[test]
fn cuerpo_stream_opencode_go_manda_none_tal_cual() {
    use crate::llm::red::construir_cuerpo_stream;
    let opciones = AiChatOptions {
        temperature: 0.2,
        reasoning_effort: Some("none".into()),
        sesion_externa: None,
    };
    let body = construir_cuerpo_stream(
        "opencode-go",
        "hy4-flash",
        &[AiMessage::texto("user", "hola")],
        &opciones,
        &[],
    );
    assert_eq!(body["reasoning_effort"], "none");
}

#[test]
fn validar_mensajes_no_recorta_system_ni_user_con_historial_largo() {
    let mut mensajes = vec![
        AiMessage::texto("system", "sistema"),
        AiMessage::texto("user", "haz algo"),
    ];
    for i in 0..20 {
        let mut assistant = AiMessage::texto("assistant", "");
        assistant.tool_calls = Some(vec![AiToolCall {
            id: format!("call_{i}"),
            nombre: "file_read".into(),
            argumentos: serde_json::json!({}),
        }]);
        mensajes.push(assistant);
        let mut tool = AiMessage::texto("tool", "ok");
        tool.tool_call_id = Some(format!("call_{i}"));
        mensajes.push(tool);
    }
    let result = validar_mensajes(mensajes).expect("debe validar");
    assert_eq!(result.first().map(|m| m.role.as_str()), Some("system"));
    assert_eq!(result.get(1).map(|m| m.role.as_str()), Some("user"));
    assert_eq!(result.len(), 42);
}

#[test]
fn cliente_http_es_lazy_y_compartido_entre_clones() {
    let servicio = LlmProviderService::new(LlavesProveedor::default());
    assert!(servicio.client.get().is_none(), "no se construye al crear");
    let cliente = servicio.cliente();
    assert!(servicio.client.get().is_some(), "se construye al primer uso");
    let clon = servicio.clone();
    assert!(
        std::ptr::eq(cliente, clon.cliente()),
        "los clones comparten el cliente perezoso"
    );
}
