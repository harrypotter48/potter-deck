// Escenarios de 018-calendar-statusbar (el Reloj de los Weasley): núcleo puro y configuración.
// Cada comentario `RF-n.xk` enlaza el test con su escenario en specs/changes/018-calendar-statusbar/spec.md.
use std::fs;
use std::path::{Path, PathBuf};

use potterdeck::calendar::{
    Auth, BarView, Cache, CalendarConfig, Coalescer, Event, Position, Step, auth_after_request,
    bar_view, click_command, decide, is_urgent, open_calendar, pick_next, remaining_text, render,
    sanitize_title,
};
use potterdeck::config;
use potterdeck::doctor::{CalendarCheck, Check, Inputs, Level, run_checks};
use potterdeck::tools::Env;

const DAY: i64 = 1_728_000_000; // un día a las 00:00 UTC
const NOW: i64 = DAY + 10 * 3600; // 10:00

fn ev(title: &str, calendar: &str, start: i64, end: i64) -> Event {
    Event {
        title: title.into(),
        calendar: calendar.into(),
        start,
        end,
        all_day: false,
        declined: false,
    }
}

fn on(config: &str) -> (CalendarConfig, Vec<String>) {
    let (parsed, warnings) = config::parse(config);
    (parsed.calendar, warnings)
}

fn enabled() -> CalendarConfig {
    CalendarConfig {
        enabled: true,
        ..CalendarConfig::default()
    }
}

// ---------------------------------------------------------------- RF-1 · configuración

#[test]
fn rf_1_h1_every_calendar_key_is_read() {
    // RF-1.H1
    let text = "[calendar]\nenabled = true\ncalendars = [\"Trabajo\", \"Personal\"]\nshow_declined = true\n\n[calendar.statusbar]\nenabled = false\nposition = \"top\"\nformat = \"{title} @ {start}\"\nurgent_at_minutes = 15\nhide_when_empty = true\n";
    let (calendar, warnings) = on(text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(calendar.enabled);
    assert_eq!(calendar.calendars, ["Trabajo", "Personal"]);
    assert!(calendar.show_declined);
    assert!(!calendar.bar.enabled);
    assert_eq!(calendar.bar.position, Position::Top);
    assert_eq!(calendar.bar.format, "{title} @ {start}");
    assert_eq!(calendar.bar.urgent_at_minutes, 15);
    assert!(calendar.bar.hide_when_empty);
}

#[test]
fn rf_1_e1_without_section_the_defaults_apply_and_it_is_off() {
    // RF-1.E1
    let (calendar, warnings) = on("");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!calendar.enabled);
    assert!(calendar.calendars.is_empty());
    assert!(!calendar.show_declined);
    assert!(calendar.bar.enabled);
    assert_eq!(calendar.bar.position, Position::Bottom);
    assert_eq!(calendar.bar.format, "{title} · en {remaining}");
    assert_eq!(calendar.bar.urgent_at_minutes, 5);
    assert!(!calendar.bar.hide_when_empty);
}

#[test]
fn rf_1_f1_a_negative_urgency_warns_with_line_and_key() {
    // RF-1.F1
    let (calendar, warnings) = on("[calendar.statusbar]\nurgent_at_minutes = -1\n");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("línea 2") && warnings[0].contains("urgent_at_minutes"),
        "{warnings:?}"
    );
    assert_eq!(calendar.bar.urgent_at_minutes, 5);
}

// ---------------------------------------------------------------- RF-2 · validación

#[test]
fn rf_2_h1_an_invalid_value_warns_and_the_rest_of_the_file_survives() {
    // RF-2.H1 (convención del repo, spec 003: la clave inválida conserva su valor por defecto y el resto se aplica)
    let (calendar, warnings) = on(
        "[calendar]\nenabled = true\nshow_declined = \"si\"\n[calendar.statusbar]\nurgent_at_minutes = 9\n",
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("línea 3"), "{warnings:?}");
    assert!(calendar.enabled && !calendar.show_declined);
    assert_eq!(calendar.bar.urgent_at_minutes, 9);
}

#[test]
fn rf_2_e1_an_empty_calendar_list_means_all_of_them() {
    // RF-2.E1
    let (calendar, warnings) = on("[calendar]\ncalendars = []\n");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(calendar.calendars.is_empty());
    let events = [ev("Reunión", "Cualquiera", NOW + 600, NOW + 1200)];
    assert!(pick_next(&events, NOW, &calendar.calendars, false).is_some());
}

#[test]
fn rf_2_f1_an_unknown_position_lists_the_valid_ones() {
    // RF-2.F1
    let (calendar, warnings) = on("[calendar.statusbar]\nposition = \"left\"\n");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("top") && warnings[0].contains("bottom"),
        "{warnings:?}"
    );
    assert_eq!(calendar.bar.position, Position::Bottom);
}

// ---------------------------------------------------------------- RF-3 · permiso

#[test]
fn rf_3_h1_an_undecided_permission_is_requested_once() {
    // RF-3.H1
    assert_eq!(decide(Auth::NotDetermined, true), Step::RequestOnce);
}

#[test]
fn rf_3_e1_disabled_never_touches_eventkit() {
    // RF-3.E1
    for auth in [
        Auth::NotDetermined,
        Auth::Denied,
        Auth::Restricted,
        Auth::Granted,
    ] {
        assert_eq!(decide(auth, false), Step::Skip, "{auth:?}");
    }
}

#[test]
fn rf_3_f1_a_failed_request_ends_without_permission() {
    // RF-3.F1
    assert_eq!(auth_after_request(Err("fallo".into())), Auth::Denied);
    assert_eq!(auth_after_request(Ok(false)), Auth::Denied);
    assert_eq!(auth_after_request(Ok(true)), Auth::Granted);
    let view = bar_view(
        &enabled(),
        auth_after_request(Err("fallo".into())),
        None,
        NOW,
        0,
        80,
    );
    assert_eq!(
        view,
        BarView::Text {
            text: "Calendario sin permiso".into(),
            urgent: false
        }
    );
}

#[test]
fn rf_3_s1_a_granted_permission_is_not_asked_again_and_only_reads() {
    // RF-3.S1
    assert_eq!(decide(Auth::Granted, true), Step::Read);
    assert_ne!(decide(Auth::Denied, true), Step::RequestOnce);
}

// ---------------------------------------------------------------- RF-4 · sin permiso

#[test]
fn rf_4_h1_denied_shows_the_no_permission_text() {
    // RF-4.H1
    let view = bar_view(&enabled(), Auth::Denied, None, NOW, 0, 80);
    assert_eq!(
        view,
        BarView::Text {
            text: "Calendario sin permiso".into(),
            urgent: false
        }
    );
}

#[test]
fn rf_4_e1_restricted_reads_like_denied() {
    // RF-4.E1
    assert_eq!(
        bar_view(&enabled(), Auth::Restricted, None, NOW, 0, 80),
        bar_view(&enabled(), Auth::Denied, None, NOW, 0, 80)
    );
}

#[test]
fn rf_4_f1_denied_never_reads_nor_asks_again() {
    // RF-4.F1
    assert_eq!(decide(Auth::Denied, true), Step::ShowNoPermission);
    assert_eq!(decide(Auth::Restricted, true), Step::ShowNoPermission);
}

#[test]
fn rf_4_s1_without_a_granted_permission_no_event_is_read_or_shown() {
    // RF-4.S1 · INV-3
    let events = [ev("Secreto", "Trabajo", NOW + 60, NOW + 600)];
    for auth in [Auth::NotDetermined, Auth::Denied, Auth::Restricted] {
        assert_ne!(decide(auth, true), Step::Read, "{auth:?}");
        let BarView::Text { text, .. } = bar_view(&enabled(), auth, events.first(), NOW, 0, 80)
        else {
            panic!("la barra debe mostrar un texto");
        };
        assert!(!text.contains("Secreto"), "{auth:?}: {text}");
    }
}

// ---------------------------------------------------------------- RF-5 · próximo evento

#[test]
fn rf_5_h1_the_next_event_is_the_earliest_upcoming_one() {
    // RF-5.H1
    let events = [
        ev("Tarde", "Trabajo", NOW + 5 * 3600, NOW + 6 * 3600),
        ev("Standup", "Trabajo", NOW + 1800, NOW + 3600),
    ];
    assert_eq!(
        pick_next(&events, NOW, &[], false).map(|e| e.title.as_str()),
        Some("Standup")
    );
}

#[test]
fn rf_5_e1_an_event_in_progress_wins_over_a_later_one() {
    // RF-5.E1
    let events = [
        ev("Pronto", "Trabajo", NOW + 300, NOW + 900),
        ev("En curso", "Trabajo", NOW - 600, NOW + 1200),
    ];
    assert_eq!(
        pick_next(&events, NOW, &[], false).map(|e| e.title.as_str()),
        Some("En curso")
    );
}

#[test]
fn rf_5_e2_all_day_events_and_the_far_future_do_not_count() {
    // RF-5.E2
    let mut all_day = ev("Cumpleaños", "Personal", DAY, DAY + 86_400);
    all_day.all_day = true;
    assert!(pick_next(&[all_day], NOW, &[], false).is_none());
    let far = ev("Mañana tarde", "Trabajo", NOW + 25 * 3600, NOW + 26 * 3600);
    assert!(pick_next(&[far], NOW, &[], false).is_none());
}

#[test]
fn rf_5_f1_a_failed_read_keeps_the_last_events() {
    // RF-5.F1
    let mut cache = Cache::default();
    cache.apply(Ok(vec![ev("Standup", "Trabajo", NOW + 60, NOW + 600)]));
    cache.apply(Err("EventKit falló".into()));
    assert_eq!(cache.events().len(), 1);
    assert_eq!(cache.events()[0].title, "Standup");
}

#[test]
fn rf_5_s1_unchosen_calendars_are_never_shown() {
    // RF-5.S1
    let events = [
        ev("Dentista", "Personal", NOW + 60, NOW + 600),
        ev("Standup", "Trabajo", NOW + 900, NOW + 1500),
    ];
    let chosen = ["Trabajo".to_string()];
    assert_eq!(
        pick_next(&events, NOW, &chosen, false).map(|e| e.title.as_str()),
        Some("Standup")
    );
    assert!(pick_next(&events[..1], NOW, &chosen, false).is_none());
}

#[test]
fn rf_5_e3_declined_events_are_hidden_unless_asked() {
    // RF-5.E3 (extra): `show_declined`
    let mut declined = ev("Rechazada", "Trabajo", NOW + 60, NOW + 600);
    declined.declined = true;
    assert!(pick_next(std::slice::from_ref(&declined), NOW, &[], false).is_none());
    assert!(pick_next(std::slice::from_ref(&declined), NOW, &[], true).is_some());
}

// ---------------------------------------------------------------- RF-6 · formato

#[test]
fn rf_6_h1_the_default_format_reads_title_and_minutes() {
    // RF-6.H1
    let event = ev("Standup", "Trabajo", NOW + 12 * 60, NOW + 40 * 60);
    assert_eq!(
        render("{title} · en {remaining}", &event, NOW, 0, 80),
        "Standup · en 12 min"
    );
}

#[test]
fn rf_6_e1_remaining_switches_to_hours_and_to_now() {
    // RF-6.E1
    assert_eq!(
        remaining_text(&ev("a", "c", NOW + 3900, NOW + 5000), NOW),
        "1 h 05 min"
    );
    assert_eq!(
        remaining_text(&ev("a", "c", NOW - 60, NOW + 5000), NOW),
        "ahora"
    );
    assert_eq!(
        remaining_text(&ev("a", "c", NOW + 30, NOW + 5000), NOW),
        "1 min"
    );
}

#[test]
fn rf_6_e2_start_end_and_calendar_markers_use_the_local_offset() {
    // RF-6.E2 (extra): hora local con desfase inyectado
    let event = ev(
        "Demo",
        "Trabajo",
        DAY + 9 * 3600 + 30 * 60,
        DAY + 10 * 3600 + 15 * 60,
    );
    assert_eq!(
        render("{start}-{end} [{calendar}]", &event, NOW - 3600, 3600, 80),
        "10:30-11:15 [Trabajo]"
    );
}

#[test]
fn rf_6_f1_an_unknown_marker_is_left_as_written() {
    // RF-6.F1
    let event = ev("Standup", "Trabajo", NOW + 600, NOW + 1200);
    assert_eq!(render("{title} {foo}", &event, NOW, 0, 80), "Standup {foo}");
}

#[test]
fn rf_6_s1_hostile_titles_become_one_short_clean_line() {
    // RF-6.S1
    let nasty = format!("Línea1\nLínea2\u{1b}[31m\t{}", "x".repeat(300));
    let event = ev(&nasty, "Trabajo", NOW + 600, NOW + 1200);
    let line = render("{title} · en {remaining}", &event, NOW, 0, 60);
    assert!(!line.chars().any(char::is_control), "{line:?}");
    assert!(line.chars().count() <= 60, "{}", line.chars().count());
    assert!(line.contains('…') && line.ends_with("10 min"), "{line}");
    assert_eq!(sanitize_title("a\nb\u{7}c"), "a bc");
}

// ---------------------------------------------------------------- RF-7 · urgencia

#[test]
fn rf_7_h1_it_is_urgent_four_minutes_before() {
    // RF-7.H1
    assert!(is_urgent(&ev("a", "c", NOW + 4 * 60, NOW + 3600), NOW, 5));
}

#[test]
fn rf_7_e1_the_threshold_is_inclusive() {
    // RF-7.E1
    assert!(is_urgent(&ev("a", "c", NOW + 5 * 60, NOW + 3600), NOW, 5));
    assert!(!is_urgent(&ev("a", "c", NOW + 6 * 60, NOW + 3600), NOW, 5));
}

#[test]
fn rf_7_f1_zero_minutes_only_marks_events_in_progress() {
    // RF-7.F1
    assert!(!is_urgent(&ev("a", "c", NOW + 30, NOW + 3600), NOW, 0));
    assert!(is_urgent(&ev("a", "c", NOW - 30, NOW + 3600), NOW, 0));
}

// ---------------------------------------------------------------- RF-8 · refresco

#[test]
fn rf_8_e1_the_countdown_moves_without_reading_eventkit_again() {
    // RF-8.E1
    let events = [ev("Standup", "Trabajo", NOW + 12 * 60, NOW + 40 * 60)];
    let first = bar_view(&enabled(), Auth::Granted, events.first(), NOW, 0, 80);
    let later = bar_view(&enabled(), Auth::Granted, events.first(), NOW + 30, 0, 80);
    assert_eq!(
        first,
        BarView::Text {
            text: "Standup · en 12 min".into(),
            urgent: false
        }
    );
    assert_eq!(
        later,
        BarView::Text {
            text: "Standup · en 12 min".into(),
            urgent: false
        }
    );
    let much_later = bar_view(
        &enabled(),
        Auth::Granted,
        events.first(),
        NOW + 8 * 60,
        0,
        80,
    );
    assert_eq!(
        much_later,
        BarView::Text {
            text: "Standup · en 4 min".into(),
            urgent: true
        }
    );
}

#[test]
fn rf_8_f1_a_burst_of_changes_runs_one_read_at_a_time() {
    // RF-8.F1
    let mut coalescer = Coalescer::default();
    let starts = (0..100).filter(|_| coalescer.request()).count();
    assert_eq!(starts, 1);
    assert!(
        coalescer.done(),
        "los cambios llegados durante la lectura piden una más"
    );
    assert!(!coalescer.done(), "y solo una");
    assert!(
        coalescer.request(),
        "tras terminar, el siguiente cambio vuelve a leer"
    );
}

// ---------------------------------------------------------------- RF-9 · vacío

#[test]
fn rf_9_h1_no_events_reads_sin_eventos_hoy() {
    // RF-9.H1
    assert_eq!(
        bar_view(&enabled(), Auth::Granted, None, NOW, 0, 80),
        BarView::Text {
            text: "Sin eventos hoy".into(),
            urgent: false
        }
    );
}

#[test]
fn rf_9_e1_hide_when_empty_takes_no_space() {
    // RF-9.E1
    let mut config = enabled();
    config.bar.hide_when_empty = true;
    assert_eq!(
        bar_view(&config, Auth::Granted, None, NOW, 0, 80),
        BarView::Hidden
    );
}

#[test]
fn rf_9_f1_a_failed_first_read_also_reads_sin_eventos_hoy() {
    // RF-9.F1
    let mut cache = Cache::default();
    cache.apply(Err("sin datos".into()));
    let next = pick_next(cache.events(), NOW, &[], false);
    assert_eq!(
        bar_view(&enabled(), Auth::Granted, next, NOW, 0, 80),
        BarView::Text {
            text: "Sin eventos hoy".into(),
            urgent: false
        }
    );
}

#[test]
fn rf_9_e2_the_bar_is_hidden_when_either_switch_is_off() {
    // RF-9.E2 (extra): calendario o barra desactivados
    let event = ev("Standup", "Trabajo", NOW + 600, NOW + 1200);
    assert_eq!(
        bar_view(
            &CalendarConfig::default(),
            Auth::Granted,
            Some(&event),
            NOW,
            0,
            80
        ),
        BarView::Hidden
    );
    let mut config = enabled();
    config.bar.enabled = false;
    assert_eq!(
        bar_view(&config, Auth::Granted, Some(&event), NOW, 0, 80),
        BarView::Hidden
    );
}

// ---------------------------------------------------------------- RF-11 · clic

#[test]
fn rf_11_h1_a_click_opens_calendar_app() {
    // RF-11.H1
    assert_eq!(click_command(), ("open", &["-a", "Calendar"][..]));
    let mut seen = None;
    assert!(open_calendar(|program, args| {
        seen = Some((
            program.to_owned(),
            args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>(),
        ));
        Ok(())
    }));
    assert_eq!(
        seen,
        Some((
            "open".to_owned(),
            vec!["-a".to_owned(), "Calendar".to_owned()]
        ))
    );
}

#[test]
fn rf_11_e1_the_click_works_on_the_empty_message_too() {
    // RF-11.E1: la acción no depende del evento mostrado
    assert!(open_calendar(|_, _| Ok(())));
}

#[test]
fn rf_11_f1_a_failed_launch_is_swallowed() {
    // RF-11.F1
    assert!(!open_calendar(|_, _| Err(std::io::Error::other(
        "no existe"
    ))));
}

// ---------------------------------------------------------------- Invariantes

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn inv_1_the_source_never_calls_an_event_writing_api() {
    // INV-1
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        for forbidden in [
            "saveEvent",
            "removeEvent",
            "saveCalendar",
            "removeCalendar",
            "saveReminder",
        ] {
            assert!(
                !text.contains(forbidden),
                "{} usa {forbidden}",
                file.display()
            );
        }
    }
}

#[test]
fn inv_2_event_data_never_reaches_the_socket_the_wand_or_the_network() {
    // INV-2
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for name in [
        "wand",
        "workspace/control.rs",
        "wand.rs",
        "update.rs",
        "session",
        "session.rs",
    ] {
        let path = src.join(name);
        if path.is_dir() {
            rust_files(&path, &mut files);
        } else if path.exists() {
            files.push(path);
        }
    }
    assert!(!files.is_empty());
    for file in files {
        let text = fs::read_to_string(&file).unwrap().to_lowercase();
        assert!(
            !text.contains("calendar"),
            "{} menciona el calendario",
            file.display()
        );
    }
}

// ---------------------------------------------------------------- RF-12 · doctor

fn calendar_line(enabled: bool, auth: Auth) -> Check {
    let root = std::env::temp_dir().join("potterdeck-018-doctor-no-existe");
    let env = Env {
        home: root.join("home"),
        cache: root.join("cache"),
        path: vec![root.join("bin")],
    };
    let inputs = Inputs {
        env: &env,
        current: "0.2.0",
        latest: None,
        config_warnings: vec![],
        command_marks: true,
        calendar: CalendarCheck { enabled, auth },
    };
    run_checks(&inputs, "")
        .into_iter()
        .find(|check| check.title == "Calendario")
        .expect("falta la línea Calendario")
}

#[test]
fn rf_12_h1_a_granted_permission_is_ok() {
    // RF-12.H1
    let check = calendar_line(true, Auth::Granted);
    assert_eq!(check.level, Level::Ok);
    assert!(check.detail.contains("concedido"), "{}", check.detail);
}

#[test]
fn rf_12_e1_disabled_reports_it_and_ignores_the_permission() {
    // RF-12.E1
    let check = calendar_line(false, Auth::Denied);
    assert_eq!(check.level, Level::Ok);
    assert!(check.detail.contains("desactivado"), "{}", check.detail);
    assert_eq!(calendar_line(true, Auth::NotDetermined).level, Level::Warn);
}

#[test]
fn rf_12_f1_a_denied_permission_fails_and_says_where_to_change_it() {
    // RF-12.F1
    let check = calendar_line(true, Auth::Denied);
    assert_eq!(check.level, Level::Fail);
    let fix = check.fix.expect("debe indicar cómo arreglarlo");
    assert!(
        fix.contains("Ajustes del Sistema") && fix.contains("Calendarios"),
        "{fix}"
    );
    assert_eq!(calendar_line(true, Auth::Restricted).level, Level::Fail);
}

#[test]
fn rf_12_s1_doctor_never_reads_events_or_shows_titles() {
    // RF-12.S1
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/doctor.rs")).unwrap();
    for forbidden in [
        "pick_next",
        "calendar::Event",
        "eventsMatchingPredicate",
        "read_events",
    ] {
        assert!(!text.contains(forbidden), "doctor usa {forbidden}");
    }
}
