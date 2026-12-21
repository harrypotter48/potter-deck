//! `potterdeck doctor` (spec 015, RF-3, RF-4, RF-7, RF-10, RF-11, INV-1): solo lee, nunca escribe.

use crate::tools::{self, Env, Expect, Located, Tool};
use crate::update::{Check as Latest, parse_version};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

impl Level {
    fn mark(self) -> &'static str {
        match self {
            Level::Ok => "✓",
            Level::Warn => "⚠",
            Level::Fail => "✗",
        }
    }
}

/// Qué hace `--fix` por una comprobación (RF-5: solo cosas no destructivas).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Crear el enlace `potterdeck` en `~/.local/bin`.
    LinkCommand,
    /// La reparación declarada por la herramienta en el registro.
    Tool(&'static str),
}

#[derive(Debug)]
pub struct Check {
    pub action: Option<Action>,
    pub level: Level,
    pub title: String,
    pub detail: String,
    /// Orden que lo arregla.
    pub fix: Option<String>,
}

fn check(level: Level, title: impl Into<String>, detail: impl Into<String>, fix: Option<&str>) -> Check {
    Check { action: None, level, title: title.into(), detail: detail.into(), fix: fix.map(str::to_owned) }
}

fn show(version: (u64, u64, u64)) -> String {
    format!("{}.{}.{}", version.0, version.1, version.2)
}

/// Compara una herramienta con el manifiesto (RF-11).
pub fn check_tool(tool: &Tool, env: &Env, current: (u64, u64, u64), manifest: &str) -> Check {
    let mut result = check_tool_plain(tool, env, current, manifest);
    if result.level != Level::Ok && result.fix.is_some() && tool.fix.is_some() {
        result.action = Some(Action::Tool(tool.id));
    }
    result
}

fn check_tool_plain(tool: &Tool, env: &Env, current: (u64, u64, u64), manifest: &str) -> Check {
    let expect: Expect = tools::expectations(manifest, tool.id);
    let label = format!("{} · {}", tool.name, tool.purpose);
    let program = match (tool.locate)(env) {
        Located::Found(path) => path,
        Located::Broken(why) => return check(Level::Fail, label, why, Some(tool.fix_hint)),
        Located::Missing => return check(Level::Fail, label, "no está instalada", Some(tool.fix_hint)),
    };
    if expect == Expect::default() {
        // Sin entrada en el manifiesto (como zsh, del sistema) solo se comprueba que existe.
        return check(Level::Ok, label, program.display().to_string(), None);
    }
    let Some(found) = tools::version_of(&program) else {
        // RF-10: sin versión no es rota, solo no cumple el contrato.
        return check(Level::Warn, label, format!("sin versión (no responde a --version) · {}", program.display()), None);
    };
    let at = format!("{} · {}", show(found), program.display());
    if expect.minimum.is_some_and(|minimum| found < minimum) {
        let minimum = show(expect.minimum.expect("checked"));
        return check(Level::Fail, label, format!("{at} · por debajo del mínimo {minimum}"), Some(tool.fix_hint));
    }
    if expect.requires_potterdeck.is_some_and(|needed| current < needed) {
        let needed = show(expect.requires_potterdeck.expect("checked"));
        return check(Level::Warn, label, format!("{at} · exige PotterDeck {needed} o más: ejecuta `potterdeck update`"), None);
    }
    match expect.pinned {
        Some(pinned) if found < pinned => {
            check(Level::Warn, label, format!("{at} · más vieja que la fijada {}", show(pinned)), Some(tool.fix_hint))
        }
        Some(pinned) if found > pinned => {
            check(Level::Warn, label, format!("{at} · más nueva que la probada {}", show(pinned)), None)
        }
        _ => check(Level::Ok, label, at, None),
    }
}

/// Lo que `doctor` sabe del calendario: si está activado y el estado del permiso (spec 018, RF-12).
#[derive(Clone, Copy, Debug)]
pub struct CalendarCheck {
    pub enabled: bool,
    pub auth: crate::calendar::Auth,
}

impl Default for CalendarCheck {
    fn default() -> Self {
        Self { enabled: false, auth: crate::calendar::Auth::NotDetermined }
    }
}

fn calendar_check(calendar: &CalendarCheck) -> Check {
    use crate::calendar::Auth;
    if !calendar.enabled {
        return check(Level::Ok, "Calendario", "desactivado ([calendar] enabled = false)", None);
    }
    match calendar.auth {
        Auth::Granted => check(Level::Ok, "Calendario", "permiso concedido (solo lectura)", None),
        Auth::NotDetermined => check(
            Level::Warn,
            "Calendario",
            "permiso sin decidir: se pide al abrir PotterDeck.app (un binario suelto no puede pedirlo)",
            None,
        ),
        Auth::Denied | Auth::Restricted => check(
            Level::Fail,
            "Calendario",
            "permiso denegado o restringido",
            Some("Ajustes del Sistema → Privacidad y seguridad → Calendarios → PotterDeck"),
        ),
    }
}

pub struct Inputs<'a> {
    pub env: &'a Env,
    pub current: &'a str,
    /// Última release publicada; `None` si no se consultó.
    pub latest: Option<Result<Latest, String>>,
    pub config_warnings: Vec<String>,
    pub command_marks: bool,
    pub calendar: CalendarCheck,
}

pub fn run_checks(inputs: &Inputs, manifest: &str) -> Vec<Check> {
    let current = parse_version(inputs.current).unwrap_or_default();
    let mut list = Vec::new();
    list.push(match &inputs.latest {
        None => check(Level::Ok, "PotterDeck", inputs.current, None),
        Some(Ok(Latest::UpToDate)) => check(Level::Ok, "PotterDeck", format!("{} · al día", inputs.current), None),
        Some(Ok(Latest::Newer(latest))) => {
            check(Level::Warn, "PotterDeck", format!("{} · hay una más nueva: {latest}", inputs.current), Some("potterdeck update"))
        }
        // RF-7: sin red es un aviso, no un fallo.
        Some(Err(_)) => check(Level::Warn, "PotterDeck", format!("{} · no se pudo comprobar la última versión", inputs.current), None),
    });
    let linked = inputs.env.local_bin().join("potterdeck").symlink_metadata().is_ok();
    list.push(if linked || tools::Env::on_path(inputs.env, "potterdeck").is_some() {
        check(Level::Ok, "Comando potterdeck", "disponible en el PATH", None)
    } else {
        let mut missing = check(Level::Warn, "Comando potterdeck", "no está en el PATH", Some("potterdeck doctor --fix"));
        missing.action = Some(Action::LinkCommand);
        missing
    });
    list.push(if inputs.config_warnings.is_empty() {
        check(Level::Ok, "config.toml", "sin avisos", None)
    } else {
        check(Level::Warn, "config.toml", format!("{} aviso(s); `revelio` los lista", inputs.config_warnings.len()), None)
    });
    list.push(calendar_check(&inputs.calendar));
    list.push(if inputs.command_marks {
        check(Level::Ok, "Marcas de comando", "zsh las activa en los paneles nuevos", None)
    } else {
        check(Level::Warn, "Marcas de comando", "desactivadas ([terminal] command_marks = false)", None)
    });
    list.extend(tools::TOOLS.iter().map(|tool| check_tool(tool, inputs.env, current, manifest)));
    list
}

/// Texto del informe y, si hay ✗, cuántos.
pub fn render(checks: &[Check]) -> (String, usize) {
    let mut text = String::from("Diagnosticum · estado de PotterDeck\n");
    for item in checks {
        text.push_str(&format!("  {} {} — {}\n", item.level.mark(), item.title, item.detail));
        if let (Level::Fail | Level::Warn, Some(fix)) = (item.level, &item.fix) {
            text.push_str(&format!("      → {fix}\n"));
        }
    }
    let count = |level| checks.iter().filter(|item| item.level == level).count();
    let fails = count(Level::Fail);
    text.push_str(&format!("{} ✓ · {} ⚠ · {} ✗\n", count(Level::Ok), count(Level::Warn), fails));
    (text, fails)
}

/// Crea `~/.local/bin/potterdeck` apuntando a `exe`, sin pisar nada que ya exista.
pub fn link_command(env: &Env, exe: &std::path::Path) -> Result<String, String> {
    let dir = env.local_bin();
    let link = dir.join("potterdeck");
    if link.symlink_metadata().is_ok() {
        return Err(format!("{} ya existe; no lo piso", link.display()));
    }
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    std::os::unix::fs::symlink(exe, &link).map_err(|error| error.to_string())?;
    Ok(format!("enlace {} → {}", link.display(), exe.display()))
}

pub struct Fixed {
    pub title: String,
    pub result: Result<String, String>,
}

/// Aplica la reparación de cada comprobación que la tenga; una que falla no frena a las demás (RF-6).
pub fn apply_fixes(checks: &[Check], env: &Env, config: &crate::config::Config, exe: &std::path::Path) -> Vec<Fixed> {
    let mut done = Vec::new();
    let mut seen: Vec<Action> = Vec::new();
    for item in checks.iter().filter(|item| item.level != Level::Ok) {
        let Some(action) = item.action else { continue };
        if seen.contains(&action) {
            continue;
        }
        seen.push(action);
        let result = match action {
            Action::LinkCommand => link_command(env, exe),
            Action::Tool(id) => match tools::TOOLS.iter().find(|tool| tool.id == id).and_then(|tool| tool.fix) {
                Some(fix) => fix(env, config),
                None => Err("sin reparación declarada".into()),
            },
        };
        done.push(Fixed { title: item.title.clone(), result });
    }
    done
}

/// Actualiza las herramientas gestionadas (RF-8) y deja constancia de la versión resultante.
pub fn apply_updates(env: &Env) -> Vec<Fixed> {
    tools::TOOLS
        .iter()
        .filter_map(|tool| tool.update.map(|update| Fixed { title: tool.name.to_owned(), result: update(env) }))
        .collect()
}

fn render_fixed(heading: &str, list: &[Fixed]) -> String {
    let mut text = format!("{heading}\n");
    for item in list {
        match &item.result {
            Ok(done) => text.push_str(&format!("  ✓ {} — {done}\n", item.title)),
            Err(why) => text.push_str(&format!("  ✗ {} — {why}\n", item.title)),
        }
    }
    text
}

/// `doctor [--fix] [--update]`: informa y sale con error si queda algún ✗ (RF-3). Sin banderas no escribe nada.
pub fn run(args: &[&str]) -> Result<(), String> {
    let (mut fix, mut update) = (false, false);
    for arg in args {
        match *arg {
            "--fix" => fix = true,
            "--update" => update = true,
            _ => return Err("Uso: doctor [--fix] [--update]".into()),
        }
    }
    let env = Env::real();
    let (config, config_warnings) = crate::config::load();
    let latest = Some(crate::update::check(&crate::update::Source::official(), crate::term::VERSION));
    let inputs = |latest| Inputs {
        env: &env,
        current: crate::term::VERSION,
        latest,
        config_warnings: config_warnings.clone(),
        command_marks: config.command_marks,
        calendar: crate::doctor::CalendarCheck {
            enabled: config.calendar.enabled,
            // Con el calendario desactivado no se consulta el sistema; solo se lee el estado, nunca se pide.
            auth: if config.calendar.enabled { crate::calendar::system_auth() } else { crate::calendar::Auth::NotDetermined },
        },
    };
    let mut checks = run_checks(&inputs(latest), tools::MANIFEST);
    let mut worked = 0;
    let mut failed = 0;
    if fix {
        let exe = crate::update::installed_app()
            .map(|app| app.join("Contents/MacOS/potterdeck"))
            .or_else(|_| std::env::current_exe().map_err(|error| error.to_string()))?;
        let list = apply_fixes(&checks, &env, &config, &exe);
        if list.is_empty() {
            println!("Nada que reparar.");
        } else {
            print!("{}", render_fixed("Reparaciones:", &list));
        }
        worked += list.iter().filter(|item| item.result.is_ok()).count();
        failed += list.iter().filter(|item| item.result.is_err()).count();
    }
    if update {
        let list = apply_updates(&env);
        print!("{}", render_fixed("Herramientas actualizadas:", &list));
        worked += list.iter().filter(|item| item.result.is_ok()).count();
        failed += list.iter().filter(|item| item.result.is_err()).count();
    }
    if fix || update {
        // Se vuelve a mirar para mostrar cómo quedó, sin repetir la consulta de red.
        checks = run_checks(&inputs(None), tools::MANIFEST);
    }
    let (text, fails) = render(&checks);
    print!("{text}");
    if fix || update {
        println!("{worked} hecha(s) · {failed} fallida(s) · {fails} ✗ pendiente(s)");
    }
    if fails > 0 { Err(format!("{fails} comprobación(es) con ✗.")) } else { Ok(())}
}
