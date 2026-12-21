//! Spec 018: el Reloj de los Weasley. Adaptador de EventKit (solo lectura) y la barra de la ventana.
//! La lógica de decisión y de formato vive en `potterdeck::calendar`; aquí solo se habla con macOS.
use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBox, NSBoxType, NSColor, NSEvent, NSFont, NSFontWeightRegular,
    NSTabView, NSTextField, NSTitlePosition, NSView,
};
use objc2_event_kit::{
    EKEntityType, EKEventStore, EKEventStoreChangedNotification, EKParticipantStatus,
};
use objc2_foundation::{
    NSArray, NSDate, NSError, NSNotification, NSNotificationCenter, NSObjectProtocol, NSSize,
    NSString, NSTimeZone,
};
use potterdeck::calendar::{
    Auth, BarView, Cache, CalendarConfig, Coalescer, Event, Position, Step, auth_after_request,
    bar_view, decide, open_calendar, pick_next, system_auth,
};
use potterdeck::config;

use crate::terminal_view::rect;

const HEIGHT: f64 = 22.0;
const TICK: Duration = Duration::from_secs(30);
const WINDOW_SECONDS: f64 = 24.0 * 3600.0;

#[derive(Default)]
struct State {
    /// Ya se pidió el permiso en esta sesión (nunca se pide dos veces).
    requested: bool,
    /// La petición terminó; si el estado sigue «sin decidir» (binario sin bundle), cuenta como denegado.
    request_done: bool,
    auth: Option<Auth>,
    cache: Cache,
    coalescer: Coalescer,
    observer: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    /// Almacén vivo mientras se espera la respuesta del permiso.
    pending_store: Option<Retained<EKEventStore>>,
    layout: Option<Layout>,
    max_chars: usize,
}

struct Layout {
    container: Retained<NSView>,
    tabs: Retained<NSTabView>,
    bar: Retained<Bar>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State { max_chars: 100, ..State::default() });
}

static TICKER: Once = Once::new();

// ------------------------------------------------------------------ permiso

fn request_permission() {
    let store = unsafe { EKEventStore::new() };
    let block = RcBlock::new(|granted: Bool, error: *mut NSError| {
        let result = if error.is_null() {
            Ok(granted.as_bool())
        } else {
            Err("EventKit devolvió un error".to_owned())
        };
        DispatchQueue::main().exec_async(move || permission_answered(result));
    });
    unsafe { store.requestFullAccessToEventsWithCompletion(&*block as *const _ as *mut _) };
    STATE.with(|state| state.borrow_mut().pending_store = Some(store));
}

fn permission_answered(result: Result<bool, String>) {
    let auth = auth_after_request(result);
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.request_done = true;
        state.pending_store = None;
        state.auth = Some(auth);
    });
    reconfigure();
}

fn effective_auth() -> Auth {
    let raw = system_auth();
    let settled = STATE.with(|state| state.borrow().request_done);
    if raw == Auth::NotDetermined && settled {
        Auth::Denied
    } else {
        raw
    }
}

// ------------------------------------------------------------------ lectura

fn utc_offset() -> i64 {
    NSTimeZone::localTimeZone().secondsFromGMT() as i64
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// Lee las próximas 24 h. Se ejecuta fuera del hilo principal y devuelve datos planos.
fn read_events(calendars: &[String]) -> Result<Vec<Event>, String> {
    let store = unsafe { EKEventStore::new() };
    let chosen = if calendars.is_empty() {
        None
    } else {
        let all = unsafe { store.calendarsForEntityType(EKEntityType::Event) };
        let kept: Vec<_> = all
            .iter()
            .filter(|c| calendars.contains(&unsafe { c.title() }.to_string()))
            .collect();
        if kept.is_empty() {
            return Ok(Vec::new());
        }
        Some(NSArray::from_retained_slice(&kept))
    };
    let start = NSDate::now();
    let end = NSDate::dateWithTimeIntervalSinceNow(WINDOW_SECONDS);
    let predicate = unsafe {
        store.predicateForEventsWithStartDate_endDate_calendars(&start, &end, chosen.as_deref())
    };
    let found = unsafe { store.eventsMatchingPredicate(&predicate) };
    Ok(found
        .iter()
        .map(|event| unsafe {
            let declined = event.attendees().is_some_and(|people| {
                people.iter().any(|p| {
                    p.isCurrentUser() && p.participantStatus() == EKParticipantStatus::Declined
                })
            });
            Event {
                title: event.title().to_string(),
                calendar: event
                    .calendar()
                    .map(|c| c.title().to_string())
                    .unwrap_or_default(),
                start: event.startDate().timeIntervalSince1970() as i64,
                end: event.endDate().timeIntervalSince1970() as i64,
                all_day: event.isAllDay(),
                declined,
            }
        })
        .collect())
}

/// Pide una lectura; los cambios que lleguen mientras tanto se agrupan (RF-8).
fn schedule_read() {
    let launch = STATE.with(|state| state.borrow_mut().coalescer.request());
    if launch {
        spawn_read();
    }
}

fn spawn_read() {
    let calendars = config::current().calendar.calendars.clone();
    std::thread::spawn(move || {
        let result = read_events(&calendars);
        DispatchQueue::main().exec_async(move || read_finished(result));
    });
}

fn read_finished(result: Result<Vec<Event>, String>) {
    let again = STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.cache.apply(result);
        state.coalescer.done()
    });
    if again {
        spawn_read();
    }
    publish();
}

fn start_observing() {
    if STATE.with(|state| state.borrow().observer.is_some()) {
        return;
    }
    let block = RcBlock::new(|_: NonNull<NSNotification>| {
        DispatchQueue::main().exec_async(schedule_read);
    });
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(EKEventStoreChangedNotification),
            None,
            None,
            &block,
        )
    };
    STATE.with(|state| state.borrow_mut().observer = Some(observer));
}

fn stop_observing() {
    if let Some(observer) = STATE.with(|state| state.borrow_mut().observer.take()) {
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(observer.as_ref()) };
    }
}

fn start_ticker() {
    TICKER.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("PotterDeck calendar".into())
            .spawn(|| {
                loop {
                    std::thread::sleep(TICK);
                    DispatchQueue::main().exec_async(publish);
                }
            });
        if let Err(error) = spawned {
            eprintln!("PotterDeck: no se pudo iniciar el reloj del calendario: {error}");
        }
    });
}

// ------------------------------------------------------------------ orquestación

/// Aplica la configuración vigente: pide el permiso, lee o muestra el aviso. Hilo principal.
pub(crate) fn reconfigure() {
    let config = config::current();
    let calendar = &config.calendar;
    // Con el calendario desactivado no se consulta nada del sistema (RF-3.E1).
    let auth = if calendar.enabled {
        effective_auth()
    } else {
        Auth::NotDetermined
    };
    match decide(auth, calendar.enabled) {
        Step::Skip | Step::ShowNoPermission => stop_observing(),
        Step::RequestOnce => {
            stop_observing();
            let first =
                STATE.with(|state| !std::mem::replace(&mut state.borrow_mut().requested, true));
            if first {
                request_permission();
            }
        }
        Step::Read => {
            start_observing();
            start_ticker();
            schedule_read();
        }
    }
    STATE.with(|state| state.borrow_mut().auth = Some(auth));
    publish();
}

/// Recalcula lo que muestra la barra con lo que ya se sabe; no lee EventKit (RF-8).
fn publish() {
    let config = config::current();
    let view = STATE.with(|state| {
        let state = state.borrow();
        let auth = state.auth.unwrap_or(Auth::NotDetermined);
        let now = now();
        let next = pick_next(
            state.cache.events(),
            now,
            &config.calendar.calendars,
            config.calendar.show_declined,
        );
        bar_view(
            &config.calendar,
            auth,
            next,
            now,
            utc_offset(),
            state.max_chars,
        )
    });
    apply_view(&config, &view);
}

// ------------------------------------------------------------------ la barra

struct Parts {
    label: Retained<NSTextField>,
}

define_class!(
    #[unsafe(super(NSBox))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    struct Bar;

    unsafe impl NSObjectProtocol for Bar {}

    impl Bar {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            open_calendar(|program, args| std::process::Command::new(program).args(args).spawn().map(|_| ()));
        }
    }
);

fn color(rgb: alacritty_terminal::vte::ansi::Rgb) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(rgb.r) / 255.0,
        f64::from(rgb.g) / 255.0,
        f64::from(rgb.b) / 255.0,
        1.0,
    )
}

impl Bar {
    fn new(mtm: MainThreadMarker, frame: objc2_foundation::NSRect) -> Retained<Self> {
        let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        label.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(
            12.0,
            unsafe { NSFontWeightRegular },
        )));
        let this = Self::alloc(mtm).set_ivars(Parts { label });
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        this.setBoxType(NSBoxType::Custom);
        this.setTitlePosition(NSTitlePosition::NoTitle);
        this.setContentViewMargins(NSSize::new(0.0, 0.0));
        this.setBorderWidth(0.0);
        this.setCornerRadius(0.0);
        this.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        this.addSubview(&this.ivars().label);
        this
    }

    fn show(&self, text: &str, urgent: bool, config: &config::Config) {
        let label = &self.ivars().label;
        label.setStringValue(&NSString::from_str(text));
        label.setTextColor(Some(&color(if urgent {
            config.border_color
        } else {
            config.foreground
        })));
        self.setFillColor(&color(config.background));
        let bounds = self.frame();
        label.setFrame(rect(
            8.0,
            (bounds.size.height - 16.0) / 2.0,
            (bounds.size.width - 16.0).max(0.0),
            16.0,
        ));
    }
}

/// Crea el contenedor que lleva las pestañas y la barra. Es la vista de contenido de la ventana.
pub(crate) fn install(
    mtm: MainThreadMarker,
    tabs: &Retained<NSTabView>,
    frame: objc2_foundation::NSRect,
) -> Retained<NSView> {
    let container = NSView::initWithFrame(NSView::alloc(mtm), frame);
    container.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    let bar = Bar::new(mtm, rect(0.0, 0.0, frame.size.width, HEIGHT));
    tabs.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    container.addSubview(tabs);
    container.addSubview(&bar);
    STATE.with(|state| {
        state.borrow_mut().layout = Some(Layout {
            container: container.clone(),
            tabs: tabs.clone(),
            bar,
        });
    });
    let config = config::current();
    arrange(
        &config.calendar,
        config.calendar.enabled && config.calendar.bar.enabled,
    );
    container
}

/// Coloca la barra y las pestañas; con la barra oculta las pestañas ocupan todo (RF-10).
fn arrange(calendar: &CalendarConfig, visible: bool) {
    STATE.with(|state| {
        let state = state.borrow();
        let Some(layout) = &state.layout else { return };
        let full = layout.container.bounds();
        let height = if visible {
            HEIGHT.min(full.size.height)
        } else {
            0.0
        };
        layout.bar.setHidden(!visible);
        let (bar_y, tabs_y, bar_mask) = match calendar.bar.position {
            Position::Bottom => (
                0.0,
                height,
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewMaxYMargin,
            ),
            Position::Top => (
                full.size.height - height,
                0.0,
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewMinYMargin,
            ),
        };
        layout.bar.setAutoresizingMask(bar_mask);
        layout
            .bar
            .setFrame(rect(0.0, bar_y, full.size.width, height));
        layout.tabs.setFrame(rect(
            0.0,
            tabs_y,
            full.size.width,
            full.size.height - height,
        ));
    });
}

fn apply_view(config: &config::Config, view: &BarView) {
    let visible = !matches!(view, BarView::Hidden);
    arrange(&config.calendar, visible);
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(layout) = &state.layout else { return };
        let width = layout.bar.frame().size.width;
        let bar = layout.bar.clone();
        if let BarView::Text { text, urgent } = view {
            bar.show(text, *urgent, config);
        }
        // ~7 px por carácter con la fuente monoespaciada de 12 pt.
        state.max_chars = ((width - 16.0) / 7.0).max(10.0) as usize;
    });
}
