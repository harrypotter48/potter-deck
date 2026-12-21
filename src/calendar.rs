//! Spec 018: el Reloj de los Weasley. Lógica pura del calendario: elegir el próximo evento, darle
//! formato y decidir qué hacer según el permiso. No toca AppKit; de EventKit solo consulta el estado del
//! permiso (`system_auth`). La lectura de eventos vive en el binario.

/// Ventana en la que un evento futuro cuenta como «próximo».
const LOOKAHEAD_SECONDS: i64 = 24 * 3600;
/// Texto de la barra sin permiso (RF-4).
pub const NO_PERMISSION: &str = "Calendario sin permiso";
/// Texto de la barra sin eventos (RF-9).
pub const NO_EVENTS: &str = "Sin eventos hoy";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    Top,
    #[default]
    Bottom,
}

impl Position {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }
}

/// `[calendar.statusbar]`.
#[derive(Clone, Debug, PartialEq)]
pub struct BarConfig {
    pub enabled: bool,
    pub position: Position,
    pub format: String,
    pub urgent_at_minutes: u32,
    pub hide_when_empty: bool,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: Position::Bottom,
            format: "{title} · en {remaining}".into(),
            urgent_at_minutes: 5,
            hide_when_empty: false,
        }
    }
}

/// `[calendar]`. Viene desactivado: así macOS no pide el permiso sin que el usuario lo haya querido.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalendarConfig {
    pub enabled: bool,
    /// Nombres de calendario; vacío significa todos.
    pub calendars: Vec<String>,
    pub show_declined: bool,
    pub bar: BarConfig,
}

/// Un evento ya leído, en segundos desde la época. Sin referencias a objetos del sistema.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub title: String,
    pub calendar: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub declined: bool,
}

/// Estado del permiso de Calendarios.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    NotDetermined,
    Denied,
    Restricted,
    Granted,
}

/// Qué hace PotterDeck con el calendario según la configuración y el permiso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Desactivado: no se toca el sistema (RF-3).
    Skip,
    /// Pedir el permiso una sola vez.
    RequestOnce,
    /// Sin permiso: mostrar el aviso y no leer nada (INV-3).
    ShowNoPermission,
    /// Leer los eventos.
    Read,
}

pub fn decide(auth: Auth, enabled: bool) -> Step {
    match (enabled, auth) {
        (false, _) => Step::Skip,
        (true, Auth::NotDetermined) => Step::RequestOnce,
        (true, Auth::Denied | Auth::Restricted) => Step::ShowNoPermission,
        (true, Auth::Granted) => Step::Read,
    }
}

/// Resultado de la petición del permiso: un error cuenta como no concedido.
pub fn auth_after_request(result: Result<bool, String>) -> Auth {
    match result {
        Ok(true) => Auth::Granted,
        Ok(false) | Err(_) => Auth::Denied,
    }
}

/// El evento en curso, o si no el que empieza antes en las próximas 24 h (RF-5).
pub fn pick_next<'a>(
    events: &'a [Event],
    now: i64,
    calendars: &[String],
    show_declined: bool,
) -> Option<&'a Event> {
    let mut candidates = events.iter().filter(|event| {
        !event.all_day
            && event.end > now
            && (calendars.is_empty() || calendars.contains(&event.calendar))
            && (show_declined || !event.declined)
    });
    let (mut running, mut upcoming): (Option<&Event>, Option<&Event>) = (None, None);
    for event in candidates.by_ref() {
        if event.start <= now {
            if running.is_none_or(|best| event.start < best.start) {
                running = Some(event);
            }
        } else if event.start < now + LOOKAHEAD_SECONDS
            && upcoming.is_none_or(|best| event.start < best.start)
        {
            upcoming = Some(event);
        }
    }
    running.or(upcoming)
}

/// Quita saltos de línea y caracteres de control del título (RF-6).
pub fn sanitize_title(title: &str) -> String {
    title
        .chars()
        .filter_map(|c| match c {
            '\n' | '\r' | '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    if max == 0 { kept } else { format!("{kept}…") }
}

/// `12 min`, `1 h 05 min` o `ahora` si ya empezó (RF-6).
pub fn remaining_text(event: &Event, now: i64) -> String {
    if event.start <= now {
        return "ahora".into();
    }
    let minutes = (event.start - now + 59) / 60;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    }
}

fn clock(epoch: i64, utc_offset: i64) -> String {
    let day_seconds = (epoch + utc_offset).rem_euclid(86_400);
    format!("{:02}:{:02}", day_seconds / 3600, day_seconds % 3600 / 60)
}

fn substitute(format: &str, title: &str, event: &Event, now: i64, utc_offset: i64) -> String {
    let mut out = String::new();
    let mut rest = format;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let name = &after[..close];
        match name {
            "title" => out.push_str(title),
            "calendar" => out.push_str(&sanitize_title(&event.calendar)),
            "start" => out.push_str(&clock(event.start, utc_offset)),
            "end" => out.push_str(&clock(event.end, utc_offset)),
            "remaining" => out.push_str(&remaining_text(event, now)),
            other => {
                out.push('{');
                out.push_str(other);
                out.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Línea de la barra: el título se limpia y se recorta para que quepa el resto del formato (RF-6).
pub fn render(format: &str, event: &Event, now: i64, utc_offset: i64, max_chars: usize) -> String {
    let title = sanitize_title(&event.title);
    let full = substitute(format, &title, event, now, utc_offset);
    if full.chars().count() <= max_chars {
        return full;
    }
    let fixed = substitute(format, "", event, now, utc_offset)
        .chars()
        .count();
    let shortened = truncate(&title, max_chars.saturating_sub(fixed).max(1));
    truncate(
        &substitute(format, &shortened, event, now, utc_offset),
        max_chars,
    )
}

/// Urgente si está en curso o falta `urgent_at_minutes` o menos; con 0 solo si está en curso (RF-7).
pub fn is_urgent(event: &Event, now: i64, urgent_at_minutes: u32) -> bool {
    if event.start <= now && now < event.end {
        return true;
    }
    urgent_at_minutes > 0
        && event.start > now
        && event.start - now <= i64::from(urgent_at_minutes) * 60
}

/// Lo que dibuja la barra.
#[derive(Clone, Debug, PartialEq)]
pub enum BarView {
    /// No ocupa espacio.
    Hidden,
    Text {
        text: String,
        urgent: bool,
    },
}

/// Decide el contenido de la barra. `next` debe ser el resultado de `pick_next` (RF-4, RF-6, RF-9).
pub fn bar_view(
    config: &CalendarConfig,
    auth: Auth,
    next: Option<&Event>,
    now: i64,
    utc_offset: i64,
    max_chars: usize,
) -> BarView {
    if !config.enabled || !config.bar.enabled {
        return BarView::Hidden;
    }
    if auth != Auth::Granted {
        return BarView::Text {
            text: NO_PERMISSION.into(),
            urgent: false,
        };
    }
    match next {
        Some(event) => BarView::Text {
            text: render(&config.bar.format, event, now, utc_offset, max_chars),
            urgent: is_urgent(event, now, config.bar.urgent_at_minutes),
        },
        None if config.bar.hide_when_empty => BarView::Hidden,
        None => BarView::Text {
            text: NO_EVENTS.into(),
            urgent: false,
        },
    }
}

/// Últimos eventos leídos; un fallo de lectura no los borra (RF-5).
#[derive(Debug, Default)]
pub struct Cache {
    events: Vec<Event>,
}

impl Cache {
    pub fn apply(&mut self, result: Result<Vec<Event>, String>) {
        if let Ok(events) = result {
            self.events = events;
        }
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }
}

/// Agrupa los avisos de cambio: una sola lectura a la vez y, si llegaron más mientras tanto, una más (RF-8).
#[derive(Debug, Default)]
pub struct Coalescer {
    running: bool,
    pending: bool,
}

impl Coalescer {
    /// `true` si hay que empezar una lectura ahora.
    pub fn request(&mut self) -> bool {
        if self.running {
            self.pending = true;
            false
        } else {
            self.running = true;
            true
        }
    }

    /// Termina la lectura; `true` si hay que lanzar otra por los cambios que llegaron mientras.
    pub fn done(&mut self) -> bool {
        if std::mem::take(&mut self.pending) {
            true
        } else {
            self.running = false;
            false
        }
    }
}

/// Programa y argumentos que abren Calendar.app (RF-11).
pub fn click_command() -> (&'static str, &'static [&'static str]) {
    ("open", &["-a", "Calendar"])
}

/// Abre Calendar.app con el lanzador dado; un fallo no molesta (devuelve `false`).
pub fn open_calendar(spawn: impl FnOnce(&str, &[&str]) -> std::io::Result<()>) -> bool {
    let (program, args) = click_command();
    spawn(program, args).is_ok()
}

/// Estado del permiso de Calendarios según macOS. Solo lo consulta; nunca lo pide ni lee eventos.
pub fn system_auth() -> Auth {
    use objc2_event_kit::{EKAuthorizationStatus, EKEntityType, EKEventStore};
    let status = unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) };
    if status == EKAuthorizationStatus::NotDetermined {
        Auth::NotDetermined
    } else if status == EKAuthorizationStatus::Restricted {
        Auth::Restricted
    } else if status == EKAuthorizationStatus::FullAccess {
        Auth::Granted
    } else {
        // Denegado, o solo escritura: sin lectura no hay barra (INV-3).
        Auth::Denied
    }
}
