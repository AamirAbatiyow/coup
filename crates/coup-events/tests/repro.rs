use coup_events::{
    assert_trace_replays, export_regression_test, play_random_game, shrink_trace, Failure,
    FailureKind, Observation, Trace,
};

#[test]
fn exporter_writes_a_standalone_regression_test() {
    let played = play_random_game(99).expect("game");
    let mut commands = played.session.commands().to_vec();
    commands.push(coup_events::Command::Pass {
        player: coup_events::PlayerId(0),
    });
    commands.push(coup_events::Command::Pass {
        player: coup_events::PlayerId(0),
    });
    let trace = Trace {
        seed: 99,
        player_count: played.player_count,
        commands: commands.clone(),
        events: played.session.log().events(),
        failure: Failure {
            kind: FailureKind::Engine,
            message: "illegal pass after game over".into(),
            seq: None,
        },
    };
    assert!(matches!(
        coup_events::observe_commands(&commands),
        Observation::Failed(_)
    ));

    let shrunk = shrink_trace(&trace);
    assert!(shrunk.commands.len() < commands.len());
    assert!(matches!(
        coup_events::observe_commands(&shrunk.commands),
        Observation::Failed(_)
    ));

    let generated = export_regression_test(
        &Trace::from_session(
            &played.session,
            Failure {
                kind: FailureKind::Crash,
                message: "captured finished game".into(),
                seq: None,
            },
        ),
        "repro_finished_game",
    );
    assert!(generated.contains("assert_trace_replays"));
    assert!(generated.contains("TRACE_JSON"));

    let clean = Trace::from_session(
        &played.session,
        Failure {
            kind: FailureKind::Crash,
            message: "captured finished game".into(),
            seq: None,
        },
    );
    assert_trace_replays(&clean).expect("clean trace replays");
}
