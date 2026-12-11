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
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("Uso: potterdeck [directorio1 directorio2 directorio3 directorio4]");
        println!("Configuración: term config (desde un panel de PotterDeck)");
        return ExitCode::SUCCESS;
    }
    if args.len() > 4 {
        eprintln!("PotterDeck espera hasta cuatro directorios.");
        return ExitCode::FAILURE;
    }
    let fallback = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let directories = std::array::from_fn(|index| {
        args.get(index)
            .map(PathBuf::from)
            .unwrap_or_else(|| fallback.clone())
    });
    let warnings = reload::load_initial();
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("AppKit requiere el hilo principal");
        let workspace = match workspace::Workspace::new(mtm, &directories) {
            Ok(workspace) => workspace,
            Err(error) => {
                eprintln!("PotterDeck: {error}");
                return ExitCode::FAILURE;
            }
        };
        workspace.show();
        reload::watch(&workspace.window, &warnings);
        workspace.app.run();
        ExitCode::SUCCESS
    })
}
