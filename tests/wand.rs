//! Spec 017: el despachador de la Varita contra una ventana falsa, y de punta a punta por el socket.
use potterdeck::term::{Command, Control, Direction, Focus, Request, Space};
use potterdeck::wand::json::{Json, parse};
use potterdeck::wand::{PaneInfo, TabInfo, Window, handle};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Fake {
    acts: Mutex<Vec<(u64, Command)>>,
}

impl Window for Fake {
    fn tabs(&self) -> Vec<TabInfo> {
        vec![
            TabInfo { id: 1, title: "uno".into(), space: None, selected: true, panes: vec![10, 11] },
            TabInfo { id: 2, title: "dos".into(), space: Some("trabajo".into()), selected: false, panes: vec![12] },
        ]
    }

    fn panes(&self) -> Vec<PaneInfo> {
        let pane = |id, tab, running: Option<&str>, last_exit| PaneInfo {
            id,
            tab,
            cwd: format!("/tmp/p{id}"),
            alive: true,
            focused: id == 10,
            cols: 80,
            rows: 24,
            ide: false,
            running: running.map(str::to_owned),
            last_exit,
        };
        vec![pane(10, 1, None, Some(0)), pane(11, 1, Some("sleep 30"), None), pane(12, 2, None, None)]
    }

    fn act(&self, pane: u64, command: Command) -> Result<(), String> {
        if matches!(command, Command::Split(Direction::Left)) {
            return Err("modo IDE".into());
        }
        self.acts.lock().unwrap().push((pane, command));
        Ok(())
    }
}

fn ask(window: &Fake, line: &str) -> Json {
    parse(&handle(line.as_bytes(), 10, window)).expect("la respuesta siempre es JSON")
}

fn ok(reply: &Json) -> bool {
    matches!(reply.get("ok"), Some(Json::Bool(true)))
}

fn error(reply: &Json) -> String {
    assert!(!ok(reply), "{reply:?}");
    reply.get("error").and_then(Json::text).unwrap().to_owned()
}

#[test]
fn hello_echoes_the_id_and_lists_the_closed_set_of_commands() {
    let reply = ask(&Fake::default(), r#"{"v":1,"id":7,"cmd":"hello"}"#);
    assert!(ok(&reply));
    assert_eq!(reply.get("id").and_then(Json::whole), Some(7));
    let data = reply.get("data").unwrap();
    assert_eq!(data.get("protocol").and_then(Json::whole), Some(1));
    assert_eq!(data.get("potterdeck").and_then(Json::text), Some(potterdeck::term::VERSION));
    let Some(Json::List(commands)) = data.get("commands") else { panic!() };
    let names: Vec<_> = commands.iter().filter_map(Json::text).collect();
    assert!(names.contains(&"panes") && names.contains(&"split"));
    for forbidden in ["send-text", "paste", "config", "write", "keys"] {
        assert!(!names.contains(&forbidden));
    }
}

#[test]
fn tabs_and_panes_report_what_the_window_has() {
    let window = Fake::default();
    let tabs = ask(&window, r#"{"v":1,"id":"t","cmd":"tabs"}"#);
    let Some(Json::List(list)) = tabs.get("data") else { panic!() };
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].get("space").and_then(Json::text), Some("trabajo"));
    assert!(matches!(list[0].get("selected"), Some(Json::Bool(true))));
    assert_eq!(tabs.get("id").and_then(Json::text), Some("t"));

    let panes = ask(&window, r#"{"v":1,"cmd":"panes"}"#);
    let Some(Json::List(list)) = panes.get("data") else { panic!() };
    assert_eq!(list.len(), 3);
    assert_eq!(list[1].get("running").and_then(Json::text), Some("sleep 30"));
    assert_eq!(list[1].get("last_exit"), Some(&Json::Null), "sin marcas, null y no inventado");
    assert_eq!(list[0].get("last_exit").and_then(Json::whole), Some(0));
    assert_eq!(list[2].get("cwd").and_then(Json::text), Some("/tmp/p12"));
}

#[test]
fn pane_defaults_to_the_caller_and_accepts_any_id() {
    let window = Fake::default();
    assert_eq!(ask(&window, r#"{"v":1,"cmd":"pane"}"#).get("data").and_then(|d| d.get("id")).and_then(Json::whole), Some(10));
    let other = ask(&window, r#"{"v":1,"cmd":"pane","args":{"id":12}}"#);
    assert_eq!(other.get("data").and_then(|d| d.get("tab")).and_then(Json::whole), Some(2));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"pane","args":{"id":99}}"#)).contains("99"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"pane","args":{"id":-1}}"#)).contains("entero"));
}

#[test]
fn movements_run_the_same_commands_as_the_spells_on_the_calling_pane() {
    let window = Fake::default();
    for line in [
        r#"{"v":1,"cmd":"split","args":{"direction":"down"}}"#,
        r#"{"v":1,"cmd":"focus","args":{"direction":"next"}}"#,
        r#"{"v":1,"cmd":"focus","args":{"direction":"left"}}"#,
        r#"{"v":1,"cmd":"tab"}"#,
        r#"{"v":1,"cmd":"close"}"#,
        r#"{"v":1,"cmd":"space","args":{"action":"open","name":"x"}}"#,
        r#"{"v":1,"cmd":"space","args":{"action":"save"}}"#,
    ] {
        assert!(ok(&ask(&window, line)), "{line}");
    }
    let acts = window.acts.lock().unwrap();
    assert_eq!(
        *acts,
        vec![
            (10, Command::Split(Direction::Down)),
            (10, Command::Focus(Focus::Next)),
            (10, Command::Focus(Focus::Toward(Direction::Left))),
            (10, Command::NewTab),
            (10, Command::Close),
            (10, Command::Space(Space::Open("x".into()))),
            (10, Command::Space(Space::Save(None))),
        ]
    );
}

#[test]
fn a_movement_error_comes_back_as_not_ok_with_the_spell_message() {
    let reply = ask(&Fake::default(), r#"{"v":1,"cmd":"split","args":{"direction":"left"}}"#);
    assert_eq!(error(&reply), "modo IDE");
}

#[test]
fn bad_requests_explain_themselves_and_change_nothing() {
    let window = Fake::default();
    assert!(error(&ask(&window, r#"{"v":2,"cmd":"hello"}"#)).contains("versión"));
    assert!(error(&ask(&window, r#"{"cmd":"hello"}"#)).contains("versión"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"xyz"}"#)).contains("xyz"));
    assert!(error(&ask(&window, r#"{"v":1}"#)).contains("cmd"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"split"}"#)).contains("direction"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"split","args":{"direction":"sideways"}}"#)).contains("sideways"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"close","args":{"force":true}}"#)).contains("force"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"hello","extra":1}"#)).contains("extra"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"hello","args":[]}"#)).contains("args"));
    assert!(error(&ask(&window, r#"{"v":1,"id":[1],"cmd":"hello"}"#)).contains("id"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"space","args":{"action":"open"}}"#)).contains("name"));
    assert!(error(&ask(&window, "[1,2]")).contains("objeto"));
    assert!(error(&ask(&window, r#"{"v":1,"cmd":"hello""#)).contains("JSON"));
    assert!(window.acts.lock().unwrap().is_empty());
}

#[test]
fn nothing_can_write_to_a_pane_or_touch_the_config() {
    let window = Fake::default();
    for cmd in ["send-text", "paste", "keys", "config", "write", "exec"] {
        let line = format!(r#"{{"v":1,"cmd":"{cmd}","args":{{"text":"rm -rf /"}}}}"#);
        assert!(error(&ask(&window, &line)).contains("desconocido"), "{cmd}");
    }
    assert!(window.acts.lock().unwrap().is_empty());
}

#[test]
fn hostile_input_gets_an_error_and_never_a_panic() {
    let window = Fake::default();
    let big = vec![b' '; 2 << 20];
    assert!(error(&parse(&handle(&big, 1, &window)).unwrap()).contains("bytes"));
    let deep = format!(r#"{{"v":1,"cmd":"hello","args":{}1{}}}"#, "[".repeat(1000), "]".repeat(1000));
    assert!(error(&ask(&window, &deep)).contains("JSON"));
    let not_utf8 = parse(&handle(&[b'{', 0xff, 0xfe, b'}'], 1, &window)).unwrap();
    assert!(error(&not_utf8).contains("UTF-8"));
    // Entradas barajadas con un generador fijo: la respuesta siempre es JSON válido.
    let mut seed = 0x2545F4914F6CDD1Du64;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let len = (seed >> 58) as usize;
        let bytes: Vec<u8> = (0..len)
            .map(|index| b"{}[]\":,vcmdhelo1 \\u0"[((seed >> (index % 56)) as usize + index) % 20])
            .collect();
        assert!(parse(&handle(&bytes, 1, &window)).is_ok());
    }
}

#[test]
fn request_lines_built_by_term_api_are_typed() {
    let line = potterdeck::wand::request_line("pane", &["id=12", "x=true", "name=abc"]).unwrap();
    let value = parse(&line).unwrap();
    let args = value.get("args").unwrap();
    assert_eq!(args.get("id").and_then(Json::whole), Some(12));
    assert_eq!(args.get("x"), Some(&Json::Bool(true)));
    assert_eq!(args.get("name").and_then(Json::text), Some("abc"));
    assert!(potterdeck::wand::request_line("pane", &["sin-igual"]).is_err());
}

/// De punta a punta: el binario real, el hechizo `legilimens` y el socket privado.
#[test]
fn legilimens_talks_to_the_socket_and_the_old_protocol_still_works() {
    let acts = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&acts);
    let control = Control::new(std::path::Path::new(env!("CARGO_BIN_EXE_potterdeck")), move |request| match request {
        Request::Wand { pane, line } => Ok(handle(&line, pane, &Fake::default())),
        Request::Command { pane, command } => {
            seen.lock().unwrap().push((pane, command));
            Ok(String::new())
        }
        Request::Open(_) => Err("no se usa aquí".into()),
    })
    .unwrap();
    let env: Vec<_> = control.shell_env(10).unwrap();
    let run = |name: &str, args: &[&str]| {
        let mut command = std::process::Command::new(name);
        command.args(args).env_clear();
        for (key, value) in &env {
            command.env(key, value);
        }
        command.output().unwrap()
    };

    let out = run("legilimens", &["hello"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"protocol\":1"));

    let out = run("legilimens", &["pane", "id=11"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("sleep 30"));

    let out = run("legilimens", &["send-text", "text=hola"]);
    assert!(!out.status.success(), "un comando desconocido sale con 1");
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"ok\":false"));

    let out = run("legilimens", &["split", "direction=right"]);
    assert!(out.status.success());
    assert_eq!(*acts.lock().unwrap(), vec![]);

    // El protocolo de texto de siempre sigue igual (RF-2).
    assert!(run("geminio", &["down"]).status.success());
    assert_eq!(acts.lock().unwrap().len(), 1);
    assert_eq!(acts.lock().unwrap()[0].1, Command::Split(Direction::Down));

    // Sin panel, el error de siempre.
    let out = std::process::Command::new(control_dir_link(&env, "legilimens")).arg("hello").env_clear().output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("solo funciona dentro de un panel"));
}

fn control_dir_link(env: &[(String, String)], name: &str) -> std::path::PathBuf {
    let path = env.iter().find(|(key, _)| key == "PATH").unwrap().1.split(':').next().unwrap().to_owned();
    std::path::Path::new(&path).join(name)
}

// ---- docs/wand-protocol.md (RF-12): sus ejemplos se ejecutan ----
fn doc_blocks(tag: &str) -> Vec<String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/wand-protocol.md")).unwrap();
    let opening = format!("```{tag}");
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        match (&mut current, line) {
            (None, line) if line == opening => current = Some(String::new()),
            (Some(_), "```") => blocks.push(current.take().unwrap()),
            (Some(block), line) => {
                block.push_str(line);
                block.push('\n');
            }
            _ => {}
        }
    }
    blocks
}

#[test]
fn every_documented_request_does_what_the_doc_says() {
    let window = Fake::default();
    let good: Vec<String> = doc_blocks("jsonl request").iter().flat_map(|block| block.lines().map(str::to_owned).collect::<Vec<_>>()).collect();
    assert!(good.len() >= 5);
    for line in good {
        assert!(ok(&ask(&window, &line)), "debía funcionar: {line}");
    }
    let bad: Vec<String> = doc_blocks("jsonl error").iter().flat_map(|block| block.lines().map(str::to_owned).collect::<Vec<_>>()).collect();
    assert!(bad.len() >= 3);
    for line in bad {
        error(&ask(&window, &line));
    }
}

#[test]
fn the_documented_python_client_works_without_any_potterdeck_help() {
    let Ok(check) = std::process::Command::new("python3").arg("--version").output() else { return };
    if !check.status.success() {
        return;
    }
    let script = doc_blocks("python").pop().expect("el documento trae un cliente de Python");
    let control = Control::new(std::path::Path::new(env!("CARGO_BIN_EXE_potterdeck")), |request| match request {
        Request::Wand { pane, line } => Ok(handle(&line, pane, &Fake::default())),
        _ => Ok(String::new()),
    })
    .unwrap();
    let mut command = std::process::Command::new("python3");
    command.args(["-I", "-c", &script]).env_clear();
    for (key, value) in control.shell_env(10).unwrap() {
        command.env(key, value);
    }
    let out = command.output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let reply = parse(&String::from_utf8_lossy(&out.stdout)).unwrap();
    assert!(ok(&reply));
    let Some(Json::List(panes)) = reply.get("data") else { panic!() };
    assert_eq!(panes.len(), 3);
}
