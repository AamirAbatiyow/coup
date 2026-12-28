use coup_tui::app::{App, Screen};
use coup_tui::session::LocalTable;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use insta::assert_snapshot;

fn press(app: &mut App, ch: char) {
    app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
}

#[test]
fn menu_snapshot() {
    let app = App::new();
    assert_snapshot!(coup_tui::render_to_string(&app, 72, 16));
}

#[test]
fn table_hides_opponent_cards() {
    let mut app = App::new();
    app.name = "Aamir".into();
    app.start_offline(2, 4).unwrap();
    let rendered = coup_tui::render_to_string(&app, 88, 28);
    assert!(rendered.contains("ROOM SOLO"));
    assert!(rendered.contains("[??]"));
    assert!(rendered.contains("HAND"));
    assert!(rendered.contains("LOG"));
    assert_snapshot!(rendered);
}

#[test]
fn income_key_updates_the_log() {
    let mut app = App::new();
    app.name = "Aamir".into();
    app.start_offline(1, 8).unwrap();
    let before = app.snapshot.as_ref().unwrap().players[0].coins;
    if app
        .snapshot
        .as_ref()
        .unwrap()
        .legal
        .iter()
        .any(|command| matches!(command, coup_tui::engine::Command::Income))
    {
        press(&mut app, '1');
        let after = app.snapshot.as_ref().unwrap();
        assert!(after.log.iter().any(|line| line.contains("Income")));
        assert!(after.players[0].coins >= before);
    }
}

#[test]
fn help_opens_from_the_menu() {
    let mut app = App::new();
    press(&mut app, '?');
    assert_eq!(app.screen, Screen::Help);
    let rendered = coup_tui::render_to_string(&app, 72, 14);
    assert!(rendered.contains("Hidden cards stay [??]"));
}

#[test]
fn local_table_starts_with_named_hand() {
    let table = LocalTable::offline("Aamir", 1, 2).unwrap();
    let snapshot = table.snapshot();
    let you = snapshot.you.unwrap();
    assert_eq!(you.cards.len(), 2);
    assert!(snapshot.players.iter().any(|player| player.bot));
}
