use coup_events::{
    apply_event, check_invariants, fold, play_random_game, replay_commands, GameState,
};

const GAMES: u64 = 10_000;

#[test]
fn ten_thousand_random_games_are_fold_equivalent() {
    let mut total_events = 0usize;
    for seed in 0..GAMES {
        let played = play_random_game(seed).unwrap_or_else(|err| panic!("seed {seed}: {err}"));
        let events = played.session.log().events();
        assert!(!events.is_empty(), "seed {seed}: empty log");

        let mut live = GameState::unstarted();
        for (seq, event) in events.iter().enumerate() {
            live = apply_event(live, event).unwrap_or_else(|err| {
                panic!("seed {seed} seq {seq}: incremental apply failed: {err}")
            });
            let prefix = fold(&events[..=seq])
                .unwrap_or_else(|err| panic!("seed {seed} seq {seq}: prefix fold failed: {err}"));
            assert_eq!(
                live, prefix,
                "seed {seed} seq {seq}: incremental state diverged from fold(0..={seq})"
            );
        }

        let folded = fold(&events).expect("full fold");
        assert_eq!(
            played.session.state(),
            &folded,
            "seed {seed}: live state diverged from fold(log)"
        );
        let replayed = replay_commands(played.session.commands())
            .unwrap_or_else(|err| panic!("seed {seed}: command replay failed: {err}"));
        assert_eq!(
            replayed.log().events(),
            events,
            "seed {seed}: command replay produced a different event log"
        );
        assert_eq!(
            replayed.state(),
            &folded,
            "seed {seed}: command replay diverged from fold(log)"
        );
        check_invariants(&folded).unwrap_or_else(|err| panic!("seed {seed}: {err}"));
        assert!(
            folded.winner().is_some(),
            "seed {seed}: game did not finish"
        );
        total_events += events.len();
    }
    eprintln!("fold-equivalence: {GAMES} games, {total_events} events, 0 mismatches");
}
