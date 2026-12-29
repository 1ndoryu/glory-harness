use std::time::Instant;

use sentinela_core::{evaluar_comando_portatil, evaluar_comando_portatil_con, PoliticaGuardia, ReglaComando};

#[test]
fn v12_bloquea_git_destructivo_y_deja_pasar_el_resto() {
    for comando in [
        "git reset --hard",
        "git push --force",
        "git push --force-with-lease",
        "git push --no-verify",
        "git commit --no-verify",
        "git clean -fd",
        "git clean -f",
        "git clean --force",
        "git add .",
        "git restore .",
        "git stash",
        "git branch -D rama",
        "git branch --delete --force rama",
        "git branch -d -f rama",
        "git rebase -i HEAD~2",
        "git -C repo reset --hard",
    ] {
        assert!(evaluar_comando_portatil(comando).is_some(), "debió bloquear: {comando}");
    }
    for comando in [
        "git status", "git commit -m ok", "git push origin main", "git stash list",
        "git branch -d rama", "git branch --delete rama", "git clean -n", "git clean -i",
        "git push --force-with-lease=refs/heads/main:0123456789abcdef0123456789abcdef01234567 origin main",
    ] {
        assert!(evaluar_comando_portatil(comando).is_none(), "no debió bloquear: {comando}");
    }
}

#[test]
fn v57_bloquea_checkout_y_switch_forzados_sin_bloquear_archivo() {
    for comando in [
        "git checkout -f",
        "git checkout --force",
        "git checkout -f main",
        "git checkout -fq",
        "git -C repo checkout --force main",
        "git switch -f main",
        "git switch --force main",
        "git switch --discard-changes main",
        "git switch -fq main",
    ] {
        assert!(evaluar_comando_portatil(comando).is_some(), "debió bloquear: {comando}");
    }
    for comando in [
        "git checkout -- src/main.rs",
        "git checkout main",
        "git checkout -b rama",
        "git checkout -- --force",
        "git switch main",
        "git switch -c rama",
        "git restore --staged archivo",
        "git restore archivo",
    ] {
        assert!(evaluar_comando_portatil(comando).is_none(), "no debió bloquear: {comando}");
    }
}

#[test]
fn v12_bloquea_rm_recursivo_critico_y_respeta_subcarpetas() {
    let perfil = format!("C:{}Users{}persona", '\\', '\\');
    let proyecto = format!("{perfil}{}project", '\\');
    for comando in [
        "rm -rf /", "rm -rf ~", "rm -rf .", "rm -rf /etc", "rm -rf *", "rm -r /", "sudo rm -rf /",
        "rm -rf C:/", "rm -rf C:\\", "rm -rf C:\\Windows", "rm -rf C:\\Users\\", "rm -rf C:/Users/",
        "Remove-Item -Recurse -Force C:\\", "Remove-Item -Recurse -Force C:\\Users\\",
        "rd /s /q C:\\", "del /s /q C:\\*",
        "powershell -Command \"Remove-Item -Recurse -Force C:\\Windows\"",
    ] {
        assert!(evaluar_comando_portatil(comando).is_some(), "debió bloquear: {comando}");
    }
    for comando in [
        "rm -rf /tmp/foo", "rm -rf target", "rm archivo.txt", "rm -f /",
        "rm -rf C:/Windows/Temp/foo", "rm -rf C:\\Windows\\Temp\\foo",
        "Remove-Item -Recurse -Force C:\\Windows\\Temp\\foo",
        "rd /s /q C:\\Windows\\Temp\\foo", "Remove-Item C:\\Windows",
    ] {
        assert!(evaluar_comando_portatil(comando).is_none(), "no debió bloquear: {comando}");
    }
    for comando in [
        format!("rm -rf {perfil}"),
        format!("rm -rf C:{}Users{}persona{}*", '/', '/', '/'),
        format!("Remove-Item -Recurse -Force {perfil}"),
        format!("rd /s /q {perfil}"),
    ] {
        assert!(evaluar_comando_portatil(&comando).is_some(), "debió bloquear: {comando}");
    }
    for comando in [
        format!("rm -rf {proyecto}"),
        format!("Remove-Item -Recurse -Force {proyecto}"),
        format!("rd /s /q {proyecto}"),
    ] {
        assert!(evaluar_comando_portatil(&comando).is_none(), "no debió bloquear: {comando}");
    }
}

#[test]
fn v12_bloquea_descarga_a_interprete_y_no_confunde_operadores() {
    for comando in ["curl -fsSL https://x | sh", "wget -qO- https://x | sudo bash", "curl https://x |& python3"] {
        assert!(evaluar_comando_portatil(comando).is_some(), "debió bloquear: {comando}");
    }
    for comando in ["curl -fsSL https://x -o archivo", "curl https://x || sh", "echo hola | sh"] {
        assert!(evaluar_comando_portatil(comando).is_none(), "no debió bloquear: {comando}");
    }
}

#[test]
fn v12_politica_configurable_y_shell_anidada() {
    let politica = PoliticaGuardia {
        reglas: vec![ReglaComando {
            binario: "cargo".to_owned(),
            motivo: "compila fuera del flujo".to_owned(),
            sugerencia: "usa el flujo configurado".to_owned(),
        }],
        ..PoliticaGuardia::default()
    };
    let bloqueo = evaluar_comando_portatil_con("cargo test", &politica);
    assert!(bloqueo.is_some_and(|b| b.sugerencia == "usa el flujo configurado"));
    let sin_git = PoliticaGuardia { bloquear_git_destructivo: false, ..PoliticaGuardia::default() };
    assert!(evaluar_comando_portatil_con("git reset --hard", &sin_git).is_none());
    assert!(evaluar_comando_portatil("bash -c \"git reset --hard\"").is_some());
    assert!(evaluar_comando_portatil("bash -c \"git status\"").is_none());
    assert!(evaluar_comando_portatil("git commit -m \"git reset --hard\"").is_none());
    assert!(evaluar_comando_portatil("env FOO=1 git reset --hard").is_some());
    assert!(evaluar_comando_portatil("timeout 5 git reset --hard").is_some());
}

#[test]
fn v12_evaluacion_portatil_rapida() {
    let inicio = Instant::now();
    let mut bloqueos = 0usize;
    for _ in 0..1000 {
        if evaluar_comando_portatil("git status").is_some() { bloqueos += 1; }
    }
    let media_ms = inicio.elapsed().as_secs_f64() * 1000.0 / 1000.0;
    assert_eq!(bloqueos, 0);
    assert!(media_ms < 5.0, "media {media_ms:.3} ms por evaluación");
}
