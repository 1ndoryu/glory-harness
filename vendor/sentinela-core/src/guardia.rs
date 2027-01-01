/*! Guardia portátil de comandos: política pura, sin I/O ni nombres de infraestructura.

La misma evaluación sirve al hook del taller y a un consumidor embebido (`glory-harness`):
recibe texto o tokens, aplica reglas genéricas y devuelve un bloqueo con sugerencia exacta. */

/// Motivo del rechazo y comando exacto que lo sustituye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BloqueoPortatil {
    /// V181 (H153 (1)): id estable de la regla que bloquea (lo muestra `guardia explicar`).
    pub regla: &'static str,
    pub motivo: String,
    pub sugerencia: String,
}

/// Regla configurable por binario (primer token efectivo del comando).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReglaComando {
    pub binario: String,
    pub motivo: String,
    pub sugerencia: String,
}

/// Política de la guardia portátil. Por defecto bloquea las operaciones destructivas
/// evidentes; el consumidor puede desactivar familias o añadir reglas por binario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoliticaGuardia {
    pub bloquear_git_destructivo: bool,
    pub bloquear_borrado_raiz: bool,
    pub bloquear_pipas_shell: bool,
    pub reglas: Vec<ReglaComando>,
}

impl Default for PoliticaGuardia {
    fn default() -> Self {
        Self {
            bloquear_git_destructivo: true,
            bloquear_borrado_raiz: true,
            bloquear_pipas_shell: true,
            reglas: Vec::new(),
        }
    }
}

/// Evalúa un comando de shell con la política por defecto.
pub fn evaluar_comando_portatil(comando: &str) -> Option<BloqueoPortatil> {
    evaluar_comando_portatil_con(comando, &PoliticaGuardia::default())
}

/// Evalúa un comando de shell con una política explícita.
pub fn evaluar_comando_portatil_con(comando: &str, politica: &PoliticaGuardia) -> Option<BloqueoPortatil> {
    let tokens = dividir_comando(comando);
    evaluar_tokens_portatil(&tokens, politica)
}

/// Evalúa tokens ya separados (sin volver a tokenizar).
pub fn evaluar_tokens_portatil(tokens: &[String], politica: &PoliticaGuardia) -> Option<BloqueoPortatil> {
    evaluar_tokens_en(tokens, politica, 0)
}

fn evaluar_tokens_en(tokens: &[String], politica: &PoliticaGuardia, profundidad: u8) -> Option<BloqueoPortatil> {
    if profundidad > 2 { return None; }
    let efectivo = desenvolver_prefijos(tokens);
    if efectivo.is_empty() { return None; }
    if let Some(b) = regla_configurable(efectivo, politica) { return Some(b); }
    if let Some(b) = bloqueo_secretos(efectivo) { return Some(b); }
    if politica.bloquear_git_destructivo && base(&efectivo[0]) == "git" {
        if let Some(b) = bloqueo_git_portatil(efectivo) { return Some(b); }
    }
    if politica.bloquear_borrado_raiz {
        if let Some(b) = bloqueo_borrado_peligroso(efectivo) { return Some(b); }
    }
    if politica.bloquear_pipas_shell {
        if let Some(b) = bloqueo_pipa_shell(efectivo) { return Some(b); }
    }
    if let Some(inner) = comando_interno(efectivo) {
        let tokens_internos = dividir_comando(&inner);
        if let Some(b) = evaluar_tokens_en(&tokens_internos, politica, profundidad + 1) { return Some(b); }
    }
    None
}

/// Separa un comando de shell respetando comillas simples/dobles; fuera de comillas, `\` es
/// separador de rutas de Windows. Los operadores `|`, `||`, `&&`, `;` quedan como tokens propios
/// para no confundir una tubería con un `||`.
pub fn dividir_comando(comando: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut actual = String::new();
    let mut comilla: Option<char> = None;
    let mut chars = comando.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = comilla {
            // Dentro de comillas dobles solo escapan `\"` y `\\`; fuera, `\` es separador de
            // rutas de Windows y no debe comerse la letra siguiente (`C:\Windows`).
            if c == '\\' && q == '"' && matches!(chars.peek(), Some('"') | Some('\\')) {
                if let Some(sig) = chars.next() { actual.push(sig); }
                continue;
            }
            if c == q { comilla = None; } else { actual.push(c); }
            continue;
        }
        if c == '\'' || c == '"' { comilla = Some(c); continue; }
        if c.is_whitespace() {
            if !actual.is_empty() { tokens.push(std::mem::take(&mut actual)); }
            continue;
        }
        if matches!(c, '|' | '&' | ';') {
            if !actual.is_empty() { tokens.push(std::mem::take(&mut actual)); }
            if c == '|' && chars.peek() == Some(&'&') {
                chars.next();
                tokens.push("|".to_owned());
            } else if (c == '|' || c == '&') && chars.peek() == Some(&c) {
                chars.next();
                tokens.push(format!("{c}{c}"));
            } else {
                tokens.push(c.to_string());
            }
            continue;
        }
        actual.push(c);
    }
    if !actual.is_empty() { tokens.push(actual); }
    tokens
}

/// Nombre del binario sin ruta ni extensión: `C:/x/cargo.exe` → `cargo`.
fn base(token: &str) -> String {
    let nombre = token.rsplit(['/', '\\']).next().unwrap_or(token);
    let nombre = nombre.strip_suffix(".exe").unwrap_or(nombre);
    nombre.to_lowercase()
}

/// Quita prefijos neutros (`sudo`, `env`, `timeout`, `xargs`…) para evaluar el comando real.
fn desenvolver_prefijos(tokens: &[String]) -> &[String] {
    let mut i = 0usize;
    while i < tokens.len() {
        let b = base(&tokens[i]);
        if matches!(b.as_str(), "sudo" | "doas" | "env" | "command" | "nohup" | "time" | "nice" | "xargs" | "exec") {
            i = saltar_prefijo(tokens, i + 1, &b);
            continue;
        }
        if b == "timeout" {
            i = saltar_timeout(tokens, i + 1);
            continue;
        }
        break;
    }
    &tokens[i..]
}

fn saltar_prefijo(tokens: &[String], mut i: usize, prefijo: &str) -> usize {
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if t.starts_with('-') {
            i += 1;
            if matches!(t, "-u" | "-g" | "-C" | "-n" | "-p" | "-I" | "-P" | "-L" | "-s" | "-d" | "-E" | "-a") && i < tokens.len() { i += 1; }
            continue;
        }
        if prefijo == "env" && t.contains('=') && !t.starts_with('=') { i += 1; continue; }
        break;
    }
    i
}

fn saltar_timeout(tokens: &[String], mut i: usize) -> usize {
    while i < tokens.len() && tokens[i].starts_with('-') { i += 1; }
    if i < tokens.len() { i += 1; }
    i
}

fn regla_configurable(tokens: &[String], politica: &PoliticaGuardia) -> Option<BloqueoPortatil> {
    let primero = base(tokens.first()?);
    politica.reglas.iter().find(|r| base(&r.binario) == primero).map(|r| BloqueoPortatil {
        regla: "guardia-regla-configurable",
        motivo: r.motivo.clone(),
        sugerencia: r.sugerencia.clone(),
    })
}

/// Bloquea comandos que tocan un archivo de secretos (`.env`, claves ssh, credenciales de CLIs)
/// y devuelve la ruta exacta para que el agente se la pase a la persona en vez de atascarse.
fn bloqueo_secretos(tokens: &[String]) -> Option<BloqueoPortatil> {
    for token in tokens.iter().skip(1) {
        if let Some(ruta) = ruta_secreta(token) {
            return Some(BloqueoPortatil {
                regla: "guardia-secretos",
                motivo: format!("acceso a archivo de secretos bloqueado ({ruta})"),
                sugerencia: format!("pásale la ruta exacta a la persona para que lo abra, lea o cambie ella ({ruta}); tú no lo leas ni lo copies. Si solo necesitas la forma, usa una plantilla (.env.example)"),
            });
        }
    }
    None
}

/// Ruta del secreto tal como se escribió, si el token apunta a uno. Las plantillas públicas
/// (`.env.example`, `.env.sample`, `.env.template`, `.env.dist`) y las claves `.pub` pasan; un
/// token con espacios es un comando entre comillas (p. ej. `guardia comprobar "cat .env"`).
fn ruta_secreta(token: &str) -> Option<String> {
    let limpio = token.trim_matches(['"', '\'']);
    if limpio.contains(char::is_whitespace) { return None; }
    // `--env-file=.env`: la ruta que se abre es el valor tras `=`.
    let valor = if limpio.starts_with('-') { limpio.split_once('=').map_or(limpio, |(_, v)| v) } else { limpio };
    let norm = valor.replace('\\', "/").to_ascii_lowercase();
    let nombre = norm.rsplit('/').next().unwrap_or(norm.as_str());
    let plantilla = matches!(nombre, ".env.example" | ".env.sample" | ".env.template" | ".env.dist");
    let es_env = nombre == ".env" || (nombre.starts_with(".env.") && !plantilla);
    let es_clave_ssh = (norm.contains(".ssh/id_") || matches!(nombre, "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519"))
        && !nombre.ends_with(".pub");
    let es_credencial = matches!(nombre, ".netrc" | "_netrc" | ".npmrc" | ".pypirc" | ".git-credentials")
        || norm.ends_with(".aws/credentials")
        || norm.ends_with(".docker/config.json")
        || norm.ends_with(".kube/config")
        || norm.ends_with(".config/gh/hosts.yml");
    (es_env || es_clave_ssh || es_credencial).then(|| valor.to_owned())
}

fn comando_interno(tokens: &[String]) -> Option<String> {
    let primero = base(tokens.first()?);
    let shell = matches!(primero.as_str(), "bash" | "sh" | "zsh" | "dash" | "fish" | "pwsh" | "powershell" | "cmd");
    if !shell { return None; }
    let mut i = 1usize;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        let es_c = if matches!(primero.as_str(), "pwsh" | "powershell") {
            t.eq_ignore_ascii_case("-command") || t.eq_ignore_ascii_case("-c")
        } else if primero == "cmd" {
            t.eq_ignore_ascii_case("/c") || t.eq_ignore_ascii_case("/k")
        } else {
            t == "-c" || (t.starts_with('-') && !t.starts_with("--") && t.contains('c'))
        };
        if es_c && i + 1 < tokens.len() { return Some(tokens[i + 1..].join(" ")); }
        i += 1;
    }
    None
}

/// ¿Algún token antes de `--` es una bandera de fuerza (`-f`, `--force`, `--discard-changes`)?
fn bandera_fuerza(tokens: &[&String]) -> bool {
    tokens.iter().take_while(|t| t.as_str() != "--").any(|t| {
        let s = t.as_str();
        s == "--force"
            || s == "--discard-changes"
            || (s.starts_with('-') && !s.starts_with("--") && s.contains('f'))
    })
}

/// ¿Algún token es la bandera `-f`/`--force` de un push (sin mirar otras banderas)?
///
/// `--force-with-lease=<ref>:<sha>` con el SHA esperado explícito (40 hex) es la forma segura
/// y auditada de reescribir historial con respaldo (SG-194): se permite. Sin SHA esperado
/// (`--force-with-lease` a secas o `--force-with-lease=<ref>`) se sigue bloqueando.
fn fuerza_push(tokens: &[&String]) -> bool {
    if bandera_fuerza(tokens) { return true; }
    tokens.iter().take_while(|t| t.as_str() != "--").any(|t| {
        let s = t.as_str();
        match s.strip_prefix("--force-with-lease=") {
            Some(valor) => !lease_con_sha(valor),
            None => s.starts_with("--force-with-lease") || s == "--force-if-includes",
        }
    })
}

/// `--force-with-lease=<ref>:<sha>`: `true` solo con el SHA esperado (40 hex) tras `:`.
fn lease_con_sha(valor: &str) -> bool {
    valor.rsplit_once(':').is_some_and(|(_, sha)| sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()))
}

fn subcomando_git(tokens: &[String]) -> Option<(String, Vec<&String>)> {
    let mut i = 1usize;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if matches!(t, "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace") { i += 2; continue; }
        if t.starts_with("--git-dir=") || t.starts_with("--work-tree=") || t.starts_with("--namespace=") { i += 1; continue; }
        if t.starts_with('-') { i += 1; continue; }
        return Some((base(t), tokens[i + 1..].iter().collect()));
    }
    None
}

/// Reglas genéricas de Git destructivo o fuera de protocolo.
pub fn bloqueo_git_portatil(tokens: &[String]) -> Option<BloqueoPortatil> {
    if tokens.first().map(|t| base(t)).as_deref() != Some("git") { return None; }
    let (sub, args) = subcomando_git(tokens)?;
    let bloqueo = |motivo: &str, sugerencia: &str| Some(BloqueoPortatil {
        regla: "guardia-git",
        motivo: motivo.to_owned(),
        sugerencia: sugerencia.to_owned(),
    });
    match sub.as_str() {
        "push" => {
            if fuerza_push(&args) { return bloqueo("git push con force está prohibido", "git push"); }
            if args.iter().any(|t| t.as_str() == "--no-verify") {
                return bloqueo("git push --no-verify está prohibido", "git push");
            }
            None
        }
        "commit" if args.iter().any(|t| matches!(t.as_str(), "--no-verify" | "-n")) => {
            bloqueo("git commit --no-verify salta el hook de secretos", "git commit -m \"...\"")
        }
        "reset" if args.iter().any(|t| t.as_str() == "--hard") => {
            bloqueo("git reset --hard está prohibido", "git reset --soft HEAD~1")
        }
        "clean" => {
            let fuerza = args.iter().any(|t| {
                let s = t.as_str();
                s == "--force" || (s.starts_with('-') && !s.starts_with("--") && s.contains('f'))
            });
            fuerza.then(|| BloqueoPortatil {
                regla: "guardia-git",
                motivo: "git clean -f/--force está prohibido".to_owned(),
                sugerencia: "git clean -i".to_owned(),
            })
        }
        "add" if args.iter().any(|t| matches!(t.as_str(), "." | "-A" | "--all" | "-u" | "--update" | "*")) => {
            bloqueo("git add global (. / -A / -u / *) está prohibido", "git add <archivo1> <archivo2>")
        }
        "checkout" | "switch" if bandera_fuerza(&args) => {
            let sugerencia = if sub == "switch" { "git switch <rama>" } else { "git checkout -- <archivo>" };
            bloqueo("git checkout/switch con force descarta cambios locales", sugerencia)
        }
        "restore" | "checkout" if args.iter().any(|t| t.as_str() == ".") => {
            Some(BloqueoPortatil {
                regla: "guardia-git",
                motivo: format!("git {sub} . descarta cambios del árbol"),
                sugerencia: format!("git {sub} -- <archivo>"),
            })
        }
        "stash" if !args.first().is_some_and(|t| matches!(t.as_str(), "list" | "show")) => {
            bloqueo("git stash está prohibido (no muevas trabajo ajeno)", "git status")
        }
        "branch" if borra_rama_forzada(&args) => {
            bloqueo("git branch -D/--delete --force borra ramas sin validar merge", "git branch -d <rama>")
        }
        "rebase" if args.iter().any(|t| matches!(t.as_str(), "-i" | "--interactive")) => {
            bloqueo("git rebase interactivo está prohibido para agentes", "git merge --ff-only")
        }
        _ => None,
    }
}

fn borra_rama_forzada(args: &[&String]) -> bool {
    let mut borra = false;
    let mut fuerza = false;
    for t in args {
        let s = t.as_str();
        if s == "-D" { return true; }
        if s == "--delete" { borra = true; continue; }
        if s == "--force" { fuerza = true; continue; }
        if s.starts_with('-') && !s.starts_with("--") {
            if s.contains('D') { return true; }
            if s.contains('d') { borra = true; }
            if s.contains('f') { fuerza = true; }
        }
    }
    borra && fuerza
}

fn objetivos_rm(tokens: &[String]) -> (bool, Vec<&str>) {
    let mut recursivo = false;
    let mut objetivos = Vec::new();
    let mut despues_de_guion = false;
    for t in tokens.iter().skip(1) {
        let s = t.as_str();
        if !despues_de_guion && s == "--" { despues_de_guion = true; continue; }
        if !despues_de_guion && s.starts_with('-') && s != "-" {
            recursivo = recursivo || s == "--recursive"
                || (!s.starts_with("--") && (s.contains('r') || s.contains('R')));
            continue;
        }
        objetivos.push(s);
    }
    (recursivo, objetivos)
}

fn bloqueo_borrado_peligroso(tokens: &[String]) -> Option<BloqueoPortatil> {
    let primero = base(tokens.first()?);
    let (recursivo, objetivos) = match primero.as_str() {
        "rm" => objetivos_rm(tokens),
        "remove-item" => {
            let mut recursivo = false;
            let mut objetivos = Vec::new();
            for t in tokens.iter().skip(1) {
                let s = t.as_str();
                let low = s.to_ascii_lowercase();
                if matches!(low.as_str(), "-recurse" | "-rec" | "-r") { recursivo = true; continue; }
                if low.starts_with('-') { continue; }
                objetivos.push(s);
            }
            (recursivo, objetivos)
        }
        "rd" | "rmdir" | "del" | "erase" => {
            let mut recursivo = false;
            let mut objetivos = Vec::new();
            for t in tokens.iter().skip(1) {
                let s = t.as_str();
                let low = s.to_ascii_lowercase();
                if low == "/s" { recursivo = true; continue; }
                if low.starts_with('/') || low.starts_with('-') { continue; }
                objetivos.push(s);
            }
            (recursivo, objetivos)
        }
        _ => return None,
    };
    if !recursivo || !objetivos.iter().any(|o| es_ruta_critica(o)) { return None; }
    Some(BloqueoPortatil {
        regla: "guardia-borrado",
        motivo: "borrado recursivo sobre ruta crítica está prohibido".to_owned(),
        sugerencia: "borra solo una subcarpeta concreta y revisa la ruta".to_owned(),
    })
}

fn es_ruta_critica(objetivo: &str) -> bool {
    let t = objetivo.trim_matches('"').trim_matches('\'').trim_end_matches(['/', '\\']);
    if t.is_empty() { return true; }
    let minus = t.to_ascii_lowercase();
    if matches!(minus.as_str(), "~" | "$home" | "${home}" | "." | ".." | "*" | "/*" | "~/*"
        | "%userprofile%" | "$env:userprofile" | "%systemroot%" | "%windir%" | "$env:systemroot" | "$env:windir") {
        return true;
    }
    if matches!(minus.as_str(), "/bin" | "/boot" | "/dev" | "/etc" | "/home" | "/lib" | "/lib64" | "/opt" | "/proc" | "/root" | "/sbin" | "/srv" | "/sys" | "/usr" | "/var") {
        return true;
    }
    let bytes = minus.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' { return true; }
    let norm = minus.replace('\\', "/");
    if matches!(norm.as_str(), "c:/windows" | "c:/windows/system32" | "c:/windows/syswow64" | "c:/windows/*"
        | "c:/windows/system32/*" | "c:/users" | "c:/program files" | "c:/program files (x86)"
        | "c:/programdata" | "c:/system volume information" | "c:/$recycle.bin" | "c:/*") {
        return true;
    }
    if let Some(rest) = norm.strip_prefix("c:/users/") {
        if !rest.is_empty() && (!rest.contains('/') || (rest.ends_with("/*") && rest.matches('/').count() == 1)) {
            return true;
        }
    }
    false
}

fn bloqueo_pipa_shell(tokens: &[String]) -> Option<BloqueoPortatil> {
    for (i, token) in tokens.iter().enumerate() {
        if token.as_str() != "|" { continue; }
        let izquierda = &tokens[..i];
        let derecha = &tokens[i + 1..];
        let descarga = izquierda.iter().any(|t| matches!(base(t).as_str(), "curl" | "wget"));
        if descarga && primer_ejecutable(derecha).is_some_and(|b| es_interprete(&b)) {
            return Some(BloqueoPortatil {
                regla: "guardia-pipa-shell",
                motivo: "tubería de descarga directa a intérprete está prohibida".to_owned(),
                sugerencia: "descarga el script, revísalo y ejecútalo a mano".to_owned(),
            });
        }
    }
    None
}

fn primer_ejecutable(tokens: &[String]) -> Option<String> {
    let mut i = 0usize;
    while i < tokens.len() {
        let b = base(&tokens[i]);
        if matches!(b.as_str(), "sudo" | "doas" | "env" | "command" | "nohup" | "time" | "nice") {
            i += 1;
            while i < tokens.len() && tokens[i].starts_with('-') { i += 1; }
            continue;
        }
        return Some(b);
    }
    None
}

fn es_interprete(binario: &str) -> bool {
    matches!(binario, "sh" | "bash" | "zsh" | "dash" | "fish" | "pwsh" | "powershell" | "cmd" | "python" | "python3" | "node" | "perl" | "ruby")
}
