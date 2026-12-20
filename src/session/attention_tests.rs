#[test]
fn fragmented_osc_notification() {
    let mut parser = vt100::Parser::new(24, 80, 0);
    parser.process(b"\x1b]9;Build");
    assert_eq!(parser.take_attention(), (None, false));
    parser.process(b" complete\x1b\\");
    assert_eq!(
        parser.take_attention(),
        (Some("Build complete".into()), false)
    );
    assert_eq!(parser.take_attention(), (None, false));
}

#[test]
fn bell_and_osc_terminator_are_distinct() {
    let mut parser = vt100::Parser::new(24, 80, 0);
    parser.process(b"\x1b]9;Ready\x07");
    assert_eq!(parser.take_attention(), (Some("Ready".into()), false));
    parser.process(b"\x07");
    assert_eq!(parser.take_attention(), (None, true));
}

#[test]
fn progress_is_not_notification() {
    let mut parser = vt100::Parser::new(24, 80, 0);
    parser.process(b"\x1b]9;4;1;50\x1b\\");
    assert_eq!(parser.take_attention(), (None, false));
}
