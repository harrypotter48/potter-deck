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

#[derive(Debug)]
pub struct Check {
    pub level: Level,
    pub title: String,
    pub detail: String,
    /// Orden que lo arregla.
    pub fix: Option<String>,
}

fn check(level: Level, title: impl Into<String>, detail: impl Into<String>, fix: Option<&str>) -> Check {
    Check { level, title: title.into(), detail: detail.into(), fix: fix.map(str::to_owned) }
}

fn show(version: (u64, u64, u64)) -> String {
    format!("{}.{}.{}", version.0, version.1, version.2)
}

/// Compara una herramienta con el manifiesto (RF-11).
pub fn check_tool(tool: &Tool, env: &Env, current: (u64, u64, u64), manifest: &str) -> Check {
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

pub struct Inputs<'a> {
    pub env: &'a Env,
    pub current: &'a str,
    /// Última release publicada; `None` si no se consultó.
    pub latest: Option<Result<Latest, String>>,
    pub config_warnings: Vec<String>,
    pub command_marks: bool,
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
        check(Level::Warn, "Comando potterdeck", "no está en el PATH", Some("potterdeck doctor --fix"))
    });
    list.push(if inputs.config_warnings.is_empty() {
        check(Level::Ok, "config.toml", "sin avisos", None)
    } else {
        check(Level::Warn, "config.toml", format!("{} aviso(s); `revelio` los lista", inputs.config_warnings.len()), None)
    });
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

/// `doctor`: informa y sale con error si hay algún ✗ (RF-3).
pub fn run(args: &[&str]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("Uso: doctor".into());
    }
    let env = Env::real();
    let latest = Some(crate::update::check(&crate::update::Source::official(), crate::term::VERSION));
    let (config, config_warnings) = crate::config::load();
    let inputs = Inputs {
        env: &env,
        current: crate::term::VERSION,
        latest,
        config_warnings,
        command_marks: config.command_marks,
    };
    let (text, fails) = render(&run_checks(&inputs, tools::MANIFEST));
    print!("{text}");
    if fails > 0 { Err(format!("{fails} comprobación(es) con ✗.")) } else { Ok(()) }
}
