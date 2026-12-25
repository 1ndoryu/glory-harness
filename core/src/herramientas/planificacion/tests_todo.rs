use super::*;
use uuid::Uuid;

fn ctx_con_todo(store: TodoCompartida) -> AgentToolContext<'static> {
    let persistencia: &'static crate::contrato_tests::PersistenciaMock =
        Box::leak(Box::new(crate::contrato_tests::PersistenciaMock::default()));
    AgentToolContext {
        ambito_memoria: crate::ports::AmbitoMemoria::Global,
        user_id: Uuid::new_v4(),
        persistencia,
        web_fetch: None,
        web_search: None,
        ai_provider: None,
        sandbox_archivos: None,
        dominio: None,
        todo: Some(store),
        plan: None,
        navegador: None,
        conversacion_id: uuid::Uuid::nil(),
        tx_eventos: None,
    }
}

#[test]
fn lista_crea_actualiza_completa_y_serializa() {
    let mut lista = ListaTodo::nueva();
    assert_eq!(lista.a_texto(), "Plan actual: vacío (sin ítems).");
    let id = lista.crear("Arreglar el botón");
    assert_eq!(id, 1);
    assert_eq!(lista.crear("Probar en el preview"), 2);
    lista
        .actualizar(1, "Arreglar el botón de guardar")
        .expect("actualiza");
    assert!(lista.actualizar(99, "x").is_err(), "id inexistente falla");
    lista.completar(2).expect("completa");
    assert!(lista.completar(99).is_err());
    let texto = lista.a_texto();
    assert!(texto.contains("1. [ ] Arreglar el botón de guardar"));
    assert!(texto.contains("2. [x] Probar en el preview"));
}

#[test]
fn en_curso_es_unico_y_las_marcas_lo_reflejan() {
    let mut lista = ListaTodo::nueva();
    lista.crear("Primero");
    lista.crear("Segundo");
    lista.en_curso(1).expect("en curso");
    assert!(lista.a_texto().contains("1. [/] Primero"));
    // Solo un ítem en curso: marcar el segundo devuelve el primero a [ ].
    lista.en_curso(2).expect("en curso");
    let texto = lista.a_texto();
    assert!(texto.contains("1. [ ] Primero"), "texto: {texto}");
    assert!(texto.contains("2. [/] Segundo"), "texto: {texto}");
    assert!(lista.en_curso(99).is_err(), "id inexistente falla");
}

#[test]
fn visibles_expone_estado_serializable_y_vaciar_limpia() {
    let mut lista = ListaTodo::nueva();
    lista.crear("Uno");
    lista.en_curso(1).expect("en curso");
    let visibles = lista.visibles();
    assert_eq!(visibles.len(), 1);
    assert_eq!(visibles[0].id, 1);
    assert_eq!(visibles[0].estado, EstadoTareaVisible::EnCurso);
    lista.completar(1).expect("completa");
    assert_eq!(lista.visibles()[0].estado, EstadoTareaVisible::Completada);
    assert!(!lista.vacia());
    lista.vaciar();
    assert!(lista.vacia());
    assert_eq!(lista.a_texto(), "Plan actual: vacío (sin ítems).");
}

#[tokio::test]
async fn tool_todo_muta_la_lista_y_devuelve_el_plan() {
    let store = Arc::new(Mutex::new(ListaTodo::nueva()));
    let ctx = ctx_con_todo(store.clone());
    let r1 = ToolTodo
        .ejecutar(&ctx, json!({"accion": "crear", "texto": "Paso uno"}))
        .await
        .expect("crear");
    assert!(r1.ok);
    assert!(
        r1.contenido.contains("[ ] Paso uno"),
        "el plan se refleja en el resultado: {}",
        r1.contenido
    );
    let r2 = ToolTodo
        .ejecutar(&ctx, json!({"accion": "completar", "id": 1}))
        .await
        .expect("completar");
    assert!(r2.contenido.contains("[x] Paso uno"));
    let lista = store.lock().await;
    assert!(lista.items()[0].estado.completada());
}

#[tokio::test]
async fn tool_todo_rechaza_accion_mala_y_texto_vacio() {
    let store = Arc::new(Mutex::new(ListaTodo::nueva()));
    let ctx = ctx_con_todo(store);
    let err = ToolTodo
        .ejecutar(&ctx, json!({"accion": "borrar"}))
        .await
        .expect_err("acción desconocida");
    assert!(err.to_string().contains("desconocida"));
    let err = ToolTodo
        .ejecutar(&ctx, json!({"accion": "crear", "texto": "  "}))
        .await
        .expect_err("texto vacío");
    assert!(err.to_string().contains("vacío"));
}

#[tokio::test]
async fn registro_expone_todo_sin_efecto() {
    let mut registry = AgentToolRegistry::new();
    registrar_tool_todo(&mut registry);
    assert!(registry.ids().contains(&"todo"));
    assert!(
        !registry.tiene_efecto("todo"),
        "todo no requiere aprobación"
    );
    assert!(registry.todo().is_some(), "la store queda registrada");
    let schemas = registry.schemas_openai(None, "predeterminado");
    assert!(schemas.iter().any(|s| s["function"]["name"] == "todo"));
}

#[test]
fn bloqueo_exige_motivo_concreto_y_acotado() {
    let mut lista = ListaTodo::nueva();
    assert!(lista.bloquear("   ").is_err(), "sin motivo no hay bloqueo");
    assert!(
        lista.bloqueo().is_none(),
        "un rechazo no debe mutar la lista"
    );
    let largo = "x".repeat(MAX_MOTIVO_BLOQUEO + 1);
    assert!(lista.bloquear(&largo).is_err(), "motivo acotado");
    lista
        .bloquear("  falta la API key del proveedor  ")
        .expect("bloquea");
    let bloqueo = lista.bloqueo().expect("vigente");
    assert_eq!(bloqueo.motivo, "falta la API key del proveedor");
    assert_eq!(
        bloqueo.turnos, 0,
        "el turno en curso lo cuenta el runtime al cerrarlo"
    );
}

#[test]
fn bloqueo_cuenta_turnos_seguidos_y_un_motivo_nuevo_reinicia() {
    let mut lista = ListaTodo::nueva();
    lista.bloquear("falta credencial").expect("bloquea");
    lista.contar_turno_bloqueado();
    lista.contar_turno_bloqueado();
    lista.contar_turno_bloqueado();
    assert_eq!(
        lista.bloqueo().expect("vigente").turnos,
        3,
        "tres turnos cerrados con el mismo motivo"
    );
    // Repetir el MISMO motivo no reinicia: sigue atascado en lo mismo.
    lista.bloquear("falta credencial").expect("redeclara");
    assert_eq!(lista.bloqueo().expect("vigente").turnos, 3);
    // Un motivo distinto es un bloqueo nuevo.
    lista.bloquear("permiso denegado").expect("bloquea otro");
    assert_eq!(lista.bloqueo().expect("vigente").turnos, 0);
    // Sin bloqueo declarado, contar no inventa turnos.
    lista.desbloquear();
    lista.contar_turno_bloqueado();
    assert!(lista.bloqueo().is_none());
}

#[test]
fn el_primer_avance_del_plan_levanta_el_bloqueo() {
    let mut lista = ListaTodo::nueva();
    lista.crear("Paso uno");
    lista.bloquear("falta credencial").expect("bloquea");
    lista.contar_turno_bloqueado();
    /* Cualquier avance caduca el bloqueo: sin esto, un agente que se
     * desatasca sin llamar `desbloquear` seguiría sumando turnos y la meta
     * se pausaría en falso. */
    lista.en_curso(1).expect("en curso");
    assert!(lista.bloqueo().is_none());
    lista.bloquear("falta credencial").expect("bloquea");
    lista.completar(1).expect("completa");
    assert!(lista.bloqueo().is_none());
    lista.bloquear("falta credencial").expect("bloquea");
    lista.actualizar(1, "Paso uno bis").expect("actualiza");
    assert!(lista.bloqueo().is_none());
    lista.bloquear("falta credencial").expect("bloquea");
    lista.crear("Paso dos");
    assert!(lista.bloqueo().is_none());
    /* Un id inexistente NO levanta el bloqueo: no hubo avance, hubo error. */
    lista.bloquear("falta credencial").expect("bloquea");
    assert!(lista.en_curso(99).is_err());
    assert!(lista.bloqueo().is_some());
    lista.vaciar();
    assert!(
        lista.bloqueo().is_none(),
        "cerrar la meta vacía el plan y su bloqueo"
    );
}

#[test]
fn el_texto_del_plan_muestra_el_bloqueo_vigente() {
    let mut lista = ListaTodo::nueva();
    lista.bloquear("falta credencial").expect("bloquea");
    lista.contar_turno_bloqueado();
    assert_eq!(
        lista.a_texto(),
        "Plan actual: vacío (sin ítems).\n\
BLOQUEADO (turno 1 con este motivo): falta credencial"
    );
    lista.desbloquear();
    assert_eq!(lista.a_texto(), "Plan actual: vacío (sin ítems).");
}

#[tokio::test]
async fn tool_todo_bloquea_y_desbloquea_con_motivo() {
    let store = Arc::new(Mutex::new(ListaTodo::nueva()));
    let ctx = ctx_con_todo(store.clone());
    let err = ToolTodo
        .ejecutar(&ctx, json!({"accion": "bloquear"}))
        .await
        .expect_err("motivo requerido");
    assert!(err.to_string().contains("motivo requerido"));
    let r = ToolTodo
        .ejecutar(
            &ctx,
            json!({"accion": "bloquear", "motivo": "falta el token del usuario"}),
        )
        .await
        .expect("bloquear");
    assert!(r.contenido.contains("BLOQUEADO"), "contenido: {}", r.contenido);
    assert!(r.resumen.contains("bloqueado"), "resumen: {}", r.resumen);
    assert_eq!(
        store.lock().await.bloqueo().expect("vigente").motivo,
        "falta el token del usuario"
    );
    let r = ToolTodo
        .ejecutar(&ctx, json!({"accion": "desbloquear"}))
        .await
        .expect("desbloquear");
    assert!(!r.contenido.contains("BLOQUEADO"));
    assert!(store.lock().await.bloqueo().is_none());
}
