use potterdeck::marks::{Filter, Mark};

fn run(chunks: &[&[u8]]) -> (Vec<u8>, Vec<Mark>) {
    let mut filter = Filter::new();
    let (mut out, mut marks) = (Vec::new(), Vec::new());
    for chunk in chunks {
        filter.feed(chunk, &mut out, &mut marks);
    }
    (out, marks)
}

#[test]
fn text_without_marks_passes_unchanged() {
    let input = b"hola \x1b[31mrojo\x1b[0m\r\n\x1b]0;titulo\x07fin";
    let (out, marks) = run(&[input]);
    assert_eq!(out, input);
    assert!(marks.is_empty());
}

#[test]
fn marks_are_removed_and_read() {
    let input = b"a\x1b]133;A\x07$ \x1b]133;C;yarn test\x07salida\x1b]133;D;1\x1b\\z";
    let (out, marks) = run(&[input]);
    assert_eq!(out, b"a$ salidaz");
    assert_eq!(
        marks,
        [
            Mark::PromptStart,
            Mark::OutputStart("yarn test".into()),
            Mark::CommandEnd(Some(1)),
        ]
    );
}

#[test]
fn a_mark_split_at_any_point_gives_the_same_result() {
    let input = b"x\x1b]133;C;ls -la\x07y\x1b]133;D;0\x1b\\\x1b]133;A\x07z";
    let (expected_out, expected_marks) = run(&[input]);
    assert_eq!(expected_out, b"xyz");
    for cut in 0..=input.len() {
        let (out, marks) = run(&[&input[..cut], &input[cut..]]);
        assert_eq!(out, expected_out, "cut at {cut}");
        assert_eq!(marks, expected_marks, "cut at {cut}");
    }
    let bytes: Vec<&[u8]> = input.chunks(1).collect();
    assert_eq!(run(&bytes), (expected_out, expected_marks));
}

#[test]
fn other_sequences_that_start_alike_are_given_back_intact() {
    for input in [
        &b"\x1b]13;no\x07"[..],
        b"\x1b]1337;SetMark\x07",
        b"\x1b[133;5H",
        b"\x1b\x1b]133;A\x07",
        b"fin\x1b",
    ] {
        let (out, marks) = run(&[input]);
        let expected: Vec<u8> = if input == b"\x1b\x1b]133;A\x07" {
            b"\x1b".to_vec()
        } else if input == b"fin\x1b" {
            b"fin".to_vec()
        } else {
            input.to_vec()
        };
        assert_eq!(out, expected, "{:?}", String::from_utf8_lossy(input));
        assert_eq!(
            marks,
            if input == b"\x1b\x1b]133;A\x07" { vec![Mark::PromptStart] } else { vec![] }
        );
    }
}

#[test]
fn an_unfinished_or_too_long_mark_is_given_back() {
    let mut long = b"\x1b]133;C;".to_vec();
    long.extend(std::iter::repeat_n(b'a', 600));
    long.push(0x07);
    let (out, marks) = run(&[&long]);
    assert_eq!(out, long);
    assert!(marks.is_empty());

    let (out, marks) = run(&[b"\x1b]133;C;ls\x1bx"]);
    assert_eq!(out, b"\x1b]133;C;ls\x1bx");
    assert!(marks.is_empty());
}

#[test]
fn command_text_and_exit_code_are_cleaned() {
    let (_, marks) = run(&[b"\x1b]133;C;echo \x01hola\x07\x1b]133;D\x07\x1b]133;D;abc\x07\x1b]133;D;-3\x07"]);
    assert_eq!(
        marks,
        [
            Mark::OutputStart("echo hola".into()),
            Mark::CommandEnd(None),
            Mark::CommandEnd(None),
            Mark::CommandEnd(Some(-3)),
        ]
    );
    let long = format!("\x1b]133;C;{}\x07", "a".repeat(300));
    let (_, marks) = run(&[long.as_bytes()]);
    assert_eq!(marks, [Mark::OutputStart("a".repeat(200))]);
}
