//! La Varita (spec 017): protocolo JSON por líneas sobre el socket privado de PotterDeck.
//! Este módulo no toca AppKit: la ventana real y la de las pruebas implementan `Window`.

pub mod json;

use crate::term::{Command, Direction, Focus, Space};
use json::Json;

pub const PROTOCOL: u64 = 1;
/// Una petición de más de 16 KiB se rechaza (RF-4).
pub const MAX_REQUEST: usize = 16 * 1024;

/// Lista cerrada de órdenes (RF-10): ninguna escribe en un panel.
pub const COMMANDS: [&str; 9] = ["hello", "tabs", "panes", "pane", "split", "close", "tab", "focus", "space"];

pub struct TabInfo {
    pub id: u64,
    pub title: String,
    pub space: Option<String>,
    pub selected: bool,
    pub panes: Vec<u64>,
}

pub struct PaneInfo {
    pub id: u64,
    pub tab: u64,
    pub cwd: String,
    pub alive: bool,
    pub focused: bool,
    pub cols: u16,
    pub rows: u16,
    pub ide: bool,
    pub running: Option<String>,
    pub last_exit: Option<i32>,
}

/// Lo que la Varita necesita de la ventana. Se llama siempre desde el hilo principal.
pub trait Window {
    fn tabs(&self) -> Vec<TabInfo>;
    fn panes(&self) -> Vec<PaneInfo>;
    fn act(&self, pane: u64, command: Command) -> Result<(), String>;
}

/// Procesa una línea y devuelve la respuesta (también una línea JSON). Nunca entra en pánico (INV-2).
pub fn handle(line: &[u8], pane: u64, window: &dyn Window) -> String {
    let id;
    let result = match parse_request(line) {
        Ok(request) => {
            id = request.id.clone();
            run(&request, pane, window)
        }
        Err((request_id, why)) => {
            id = request_id;
            Err(why)
        }
    };
    let reply = match result {
        Ok(data) => Json::object(vec![
            ("v", Json::from_count(PROTOCOL as f64)),
            ("id", id),
            ("ok", Json::Bool(true)),
            ("data", data),
        ]),
        Err(why) => Json::object(vec![
            ("v", Json::from_count(PROTOCOL as f64)),
            ("id", id),
            ("ok", Json::Bool(false)),
            ("error", Json::from_text(why)),
        ]),
    };
    reply.write()
}

struct Request {
    id: Json,
    cmd: String,
    args: Vec<(String, Json)>,
}

type Failure = (Json, String);

fn parse_request(line: &[u8]) -> Result<Request, Failure> {
    let fail = |id: &Json, why: String| (id.clone(), why);
    if line.len() > MAX_REQUEST {
        return Err((Json::Null, format!("la petición pasa de {MAX_REQUEST} bytes")));
    }
    let text = std::str::from_utf8(line).map_err(|_| (Json::Null, "la petición no es UTF-8".to_owned()))?;
    let value = json::parse(text.trim()).map_err(|why| (Json::Null, format!("JSON inválido: {why}")))?;
    let Json::Object(_) = value else {
        return Err((Json::Null, "la petición debe ser un objeto JSON".into()));
    };
    let id = match value.get("id") {
        Some(id @ (Json::Number(_) | Json::Text(_))) => id.clone(),
        Some(_) => return Err((Json::Null, "«id» debe ser un número o un texto".into())),
        None => Json::Null,
    };
    match value.get("v").and_then(Json::whole) {
        Some(PROTOCOL) => {}
        _ => return Err(fail(&id, format!("versión no soportada: usa v = {PROTOCOL}"))),
    }
    let Some(cmd) = value.get("cmd").and_then(Json::text) else {
        return Err(fail(&id, "falta «cmd»".into()));
    };
    let args = match value.get("args") {
        None => Vec::new(),
        Some(Json::Object(items)) => items.clone(),
        Some(_) => return Err(fail(&id, "«args» debe ser un objeto".into())),
    };
    if let Json::Object(items) = &value
        && let Some((name, _)) = items.iter().find(|(name, _)| !matches!(name.as_str(), "v" | "id" | "cmd" | "args"))
    {
        return Err(fail(&id, format!("campo desconocido «{name}» en la petición")));
    }
    Ok(Request { id, cmd: cmd.to_owned(), args })
}

impl Request {
    /// Rechaza los argumentos que la orden no admite (RF-3).
    fn only(&self, allowed: &[&str]) -> Result<(), String> {
        match self.args.iter().find(|(name, _)| !allowed.contains(&name.as_str())) {
            Some((name, _)) => Err(format!("argumento desconocido «{name}» para {}", self.cmd)),
            None => Ok(()),
        }
    }

    fn text(&self, name: &str) -> Result<Option<&str>, String> {
        match self.args.iter().find(|(key, _)| key == name) {
            None => Ok(None),
            Some((_, Json::Text(text))) => Ok(Some(text)),
            Some(_) => Err(format!("«{name}» debe ser un texto")),
        }
    }

    fn required(&self, name: &str) -> Result<&str, String> {
        self.text(name)?.ok_or_else(|| format!("falta «{name}» para {}", self.cmd))
    }
}

fn run(request: &Request, pane: u64, window: &dyn Window) -> Result<Json, String> {
    match request.cmd.as_str() {
        "hello" => {
            request.only(&[])?;
            Ok(Json::object(vec![
                ("potterdeck", Json::from_text(crate::term::VERSION)),
                ("protocol", Json::from_count(PROTOCOL as f64)),
                ("commands", Json::List(COMMANDS.iter().map(|name| Json::from_text(*name)).collect())),
            ]))
        }
        "tabs" => {
            request.only(&[])?;
            Ok(Json::List(window.tabs().iter().map(tab_json).collect()))
        }
        "panes" => {
            request.only(&[])?;
            Ok(Json::List(window.panes().iter().map(pane_json).collect()))
        }
        "pane" => {
            request.only(&["id"])?;
            let wanted = match request.args.iter().find(|(name, _)| name == "id") {
                None => pane,
                Some((_, value)) => value.whole().ok_or("«id» debe ser un entero no negativo")?,
            };
            window
                .panes()
                .iter()
                .find(|info| info.id == wanted)
                .map(pane_json)
                .ok_or_else(|| format!("no existe el panel {wanted}"))
        }
        "split" => {
            request.only(&["direction"])?;
            let name = request.required("direction")?;
            let direction = Direction::parse(name)
                .ok_or_else(|| format!("«{name}» no es una dirección: usa {}", Direction::OPTIONS))?;
            act(window, pane, Command::Split(direction))
        }
        "close" => {
            request.only(&[])?;
            act(window, pane, Command::Close)
        }
        "tab" => {
            request.only(&[])?;
            act(window, pane, Command::NewTab)
        }
        "focus" => {
            request.only(&["direction"])?;
            let name = request.required("direction")?;
            let focus = match name {
                "next" => Focus::Next,
                "prev" => Focus::Previous,
                other => Focus::Toward(
                    Direction::parse(other)
                        .ok_or_else(|| format!("«{other}» no es una dirección: usa {}, next o prev", Direction::OPTIONS))?,
                ),
            };
            act(window, pane, Command::Focus(focus))
        }
        "space" => {
            request.only(&["action", "name"])?;
            let name = request.text("name")?.map(str::to_owned);
            let space = match request.required("action")? {
                "save" => Space::Save(name),
                "close" => Space::Close(name),
                "open" => Space::Open(name.ok_or("falta «name» para space open")?),
                other => return Err(format!("«{other}» no es una acción de space: usa save, open o close")),
            };
            act(window, pane, Command::Space(space))
        }
        other => Err(format!("comando desconocido «{other}»; los hay: {}", COMMANDS.join(", "))),
    }
}

fn act(window: &dyn Window, pane: u64, command: Command) -> Result<Json, String> {
    window.act(pane, command).map(|()| Json::Null)
}

fn tab_json(tab: &TabInfo) -> Json {
    Json::object(vec![
        ("id", Json::from_count(tab.id as f64)),
        ("title", Json::from_text(tab.title.clone())),
        ("space", Json::from_option(tab.space.clone())),
        ("selected", Json::Bool(tab.selected)),
        ("panes", Json::List(tab.panes.iter().map(|id| Json::from_count(*id as f64)).collect())),
    ])
}

fn pane_json(pane: &PaneInfo) -> Json {
    Json::object(vec![
        ("id", Json::from_count(pane.id as f64)),
        ("tab", Json::from_count(pane.tab as f64)),
        ("cwd", Json::from_text(pane.cwd.clone())),
        ("alive", Json::Bool(pane.alive)),
        ("focused", Json::Bool(pane.focused)),
        ("cols", Json::from_count(pane.cols)),
        ("rows", Json::from_count(pane.rows)),
        ("ide", Json::Bool(pane.ide)),
        ("running", Json::from_option(pane.running.clone())),
        ("last_exit", pane.last_exit.map_or(Json::Null, Json::from_count)),
    ])
}

/// Arma una petición desde `term api <cmd> clave=valor …`: enteros y true/false se envían tipados.
pub fn request_line(cmd: &str, pairs: &[&str]) -> Result<String, String> {
    let mut args = Vec::new();
    for pair in pairs {
        let (key, value) = pair
            .split_once('=')
            .filter(|(key, _)| !key.is_empty())
            .ok_or_else(|| format!("«{pair}» debe tener la forma clave=valor"))?;
        let value = match (value, value.parse::<u64>()) {
            ("true", _) => Json::Bool(true),
            ("false", _) => Json::Bool(false),
            (_, Ok(number)) if value.len() <= 15 => Json::from_count(number as f64),
            _ => Json::from_text(value),
        };
        args.push((key.to_owned(), value));
    }
    Ok(Json::object(vec![
        ("v", Json::from_count(PROTOCOL as f64)),
        ("id", Json::from_count(1.0)),
        ("cmd", Json::from_text(cmd)),
        ("args", Json::Object(args)),
    ])
    .write())
}
