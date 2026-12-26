/*! Guardia portátil de comandos: política pura, sin I/O ni nombres de infraestructura.

La misma evaluación sirve al hook del taller y a un consumidor embebido (`glory-harness`):
recibe texto o tokens, aplica reglas genéricas y devuelve un bloqueo con sugerencia exacta. */

/// Motivo del rechazo y comando exacto que lo sustituye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BloqueoPortatil {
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
    if politica.bloquear_git_destructivo && base(&efectivo[0]) == "git" {
        if let Some(b) = bloqueo_git_portatil(efectivo) { return Some(b); }
    }
    if politica.bloquear_borrado_raiz {
        if let Some(b) = bloqueo_rm_peligroso(efectivo) { return Some(b); }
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

/// Separa un comando de shell respetando comillas simples/dobles y escapes. Los operadores
/// `|`, `||`, `&&`, `;` quedan como tokens propios para no confundir una tubería con un `||`.
pub fn dividir_comando(comando: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut actual = String::new();
    let mut comilla: Option<char> = None;
    let mut escape = false;
    let mut chars = comando.chars().peekable();
    while let Some(c) = chars.next() {
        if escape { actual.push(c); escape = false; continue; }
        if c == '\\' && comilla != Some('\'') { escape = true; continue; }
        if let Some(q) = comilla {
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
        motivo: r.motivo.clone(),
        sugerencia: r.sugerencia.clone(),
    })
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
        if es_c { return tokens.get(i + 1).cloned(); }
        i += 1;
    }
    None
}

/// ¿Algún token es la bandera `-f`/`--force` de un push (sin mirar otras banderas)?
fn fuerza_push(tokens: &[&String]) -> bool {
    tokens.iter().any(|t| {
        let s = t.as_str();
        s == "--force"
            || s.starts_with("--force-with-lease")
            || s == "--force-if-includes"
            || (s.starts_with('-') && !s.starts_with("--") && s.contains('f'))
    })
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
            let hay = args.iter().any(|t| {
                let s = t.as_str();
                (s.starts_with('-') && !s.starts_with("--") && s.contains('f') && s.contains('d'))
                    || (s == "-f" && args.iter().any(|o| o.as_str() == "-d"))
            });
            hay.then(|| BloqueoPortatil {
                motivo: "git clean -fd está prohibido".to_owned(),
                sugerencia: "git clean -i".to_owned(),
            })
        }
        "add" if args.iter().any(|t| matches!(t.as_str(), "." | "-A" | "--all" | "-u" | "--update" | "*")) => {
            bloqueo("git add global (. / -A / -u / *) está prohibido", "git add <archivo1> <archivo2>")
        }
        "restore" | "checkout" if args.iter().any(|t| t.as_str() == ".") => {
            Some(BloqueoPortatil {
                motivo: format!("git {sub} . descarta cambios del árbol"),
                sugerencia: format!("git {sub} -- <archivo>"),
            })
        }
        "stash" if !args.first().is_some_and(|t| matches!(t.as_str(), "list" | "show")) => {
            bloqueo("git stash está prohibido (no muevas trabajo ajeno)", "git status")
        }
        "branch" if args.iter().any(|t| t.as_str() == "-D") => {
            bloqueo("git branch -D borra ramas sin validar merge", "git branch -d <rama>")
        }
        "rebase" if args.iter().any(|t| matches!(t.as_str(), "-i" | "--interactive")) => {
            bloqueo("git rebase interactivo está prohibido para agentes", "git merge --ff-only")
        }
        _ => None,
    }
}

fn bloqueo_rm_peligroso(tokens: &[String]) -> Option<BloqueoPortatil> {
    if base(tokens.first()?) != "rm" { return None; }
    let mut recursivo = false;
    let mut objetivos = Vec::new();
    let mut despues_de_guion = false;
    for t in tokens.iter().skip(1) {
        let s = t.as_str();
        if !despues_de_guion && s == "--" { despues_de_guion = true; continue; }
        if !despues_de_guion && s.starts_with('-') && s != "-" {
            if s == "--recursive" { recursivo = true; }
            if !s.starts_with("--") && (s.contains('r') || s.contains('R')) { recursivo = true; }
            continue;
        }
        objetivos.push(s);
    }
    if !recursivo || !objetivos.iter().any(|o| es_ruta_critica(o)) { return None; }
    Some(BloqueoPortatil {
        motivo: "rm recursivo sobre ruta crítica está prohibido".to_owned(),
        sugerencia: "borra solo una subcarpeta concreta y revisa la ruta".to_owned(),
    })
}

fn es_ruta_critica(objetivo: &str) -> bool {
    let t = objetivo.trim_matches('"').trim_end_matches('/');
    if t.is_empty() { return true; }
    matches!(t, "~" | "$HOME" | "${HOME}" | "." | ".." | "*" | "/*" | "~/*")
        || matches!(t, "/bin" | "/boot" | "/dev" | "/etc" | "/home" | "/lib" | "/lib64" | "/opt" | "/proc" | "/root" | "/sbin" | "/srv" | "/sys" | "/usr" | "/var")
}

fn bloqueo_pipa_shell(tokens: &[String]) -> Option<BloqueoPortatil> {
    for (i, token) in tokens.iter().enumerate() {
        if token.as_str() != "|" { continue; }
        let izquierda = &tokens[..i];
        let derecha = &tokens[i + 1..];
        let descarga = izquierda.iter().any(|t| matches!(base(t).as_str(), "curl" | "wget"));
        if descarga && primer_ejecutable(derecha).is_some_and(|b| es_interprete(&b)) {
            return Some(BloqueoPortatil {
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
