use coup_events::{play_random_game, Debugger, PhaseKind};

#[test]
fn time_travel_matches_prefix_fold_at_every_turn_and_phase() {
    let played = play_random_game(42).expect("game");
    let log = played.session.log();
    let debugger = Debugger::new(log);

    for record in log.records() {
        let inspection = debugger.at_event(record.seq).expect("event");
        let prefix = log.fold_through(record.seq).expect("fold");
        assert_eq!(inspection.state, prefix);
        assert_eq!(inspection.turn, record.turn);
        assert_eq!(inspection.phase, record.phase);
    }

    let mut seen_turns = Vec::new();
    for record in log.records() {
        if !seen_turns.contains(&record.turn) {
            seen_turns.push(record.turn);
            let at_turn = debugger.at_turn(record.turn).expect("turn");
            assert_eq!(at_turn.turn, record.turn);
        }
        let at_phase = debugger.at_phase(record.turn, record.phase).expect("phase");
        assert_eq!(at_phase.phase, record.phase);
        assert!(at_phase.seq <= record.seq);
    }

    let latest = debugger.latest().expect("latest");
    assert_eq!(&latest.state, played.session.state());
    assert_eq!(latest.phase, PhaseKind::GameOver);
}

#[test]
fn append_only_log_round_trips_through_json() {
    let played = play_random_game(7).expect("game");
    let json = played.session.log().to_json().expect("json");
    let restored = coup_events::EventLog::from_json(&json).expect("parse");
    assert_eq!(played.session.log(), &restored);
    assert_eq!(
        restored.fold().expect("fold"),
        played.session.state().clone()
    );
}
