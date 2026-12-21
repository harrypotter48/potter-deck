mod calendar_bar;
mod ide;
mod reload;
mod terminal_view;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use objc2::{MainThreadMarker, rc::autoreleasepool};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if potterdeck::term::invoked_as_command() {
        return match potterdeck::term::run_command(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("PotterDeck: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "doctor") {
        let rest: Vec<String> = args[1..].iter().map(|arg| arg.to_string_lossy().into_owned()).collect();
        let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
        return match potterdeck::doctor::run(&rest) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("PotterDeck: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().is_some_and(|arg| arg == "update") {
        let rest: Vec<String> = args[1..].iter().map(|arg| arg.to_string_lossy().into_owned()).collect();
        let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
        return match potterdeck::update::run(&rest) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("PotterDeck: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("potterdeck {}", potterdeck::term::VERSION);
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("Uso: potterdeck [directorio …]  (sin argumentos, recupera tus pestañas y splits o abre un panel; 2 a 4 directorios forman la rejilla)");
        println!("Actualizar: potterdeck update [--check | --rollback]; potterdeck doctor; versión: potterdeck --version");
        println!("Dentro de un panel: hechizos (muestra alohamora, reparo y revelio)");
        return ExitCode::SUCCESS;
    }
    if args.len() > 4 {
        eprintln!("PotterDeck espera hasta cuatro directorios.");
        return ExitCode::FAILURE;
    }
    // Un lanzador (Spotlight, Raycast) abre la app en «/»; en ese caso, empezar en casa.
    let fallback = std::env::current_dir()
        .ok()
        .filter(|dir| dir != std::path::Path::new("/"))
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"));
    // Sin argumentos, un solo panel; con 2 a 4 directorios, el layout crece en rejilla.
    let directories: Vec<PathBuf> = if args.is_empty() {
        vec![fallback]
    } else {
        args.iter().map(PathBuf::from).collect()
    };
    let warnings = reload::load_initial();
    // Sin argumentos y con `[session] restore`, vuelve el layout de la última vez.
    let restore = (args.is_empty() && potterdeck::config::current().restore_layout)
        .then(potterdeck::layout::load)
        .flatten()
        .filter(potterdeck::layout::Saved::is_worth_restoring);
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("AppKit requiere el hilo principal");
        let workspace = match workspace::Workspace::new(mtm, &directories, restore.as_ref()) {
            Ok(workspace) => workspace,
            Err(error) => {
                eprintln!("PotterDeck: {error}");
                return ExitCode::FAILURE;
            }
        };
        workspace.show();
        calendar_bar::reconfigure();
        potterdeck::update::spawn_background(workspace::announce);
        reload::watch(&workspace.window, &warnings);
        workspace.app.run();
        ExitCode::SUCCESS
    })
}
