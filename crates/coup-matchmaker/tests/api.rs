use std::sync::Arc;
use std::time::Duration;

use coup_matchmaker::{
    ManualClock, Matchmaker, MatchmakerConfig, MatchmakerError, PlayerId, QuickMatchOutcome,
    RoomCode, RoomPhase, Visibility,
};

fn matcher() -> Matchmaker {
    Matchmaker::new(MatchmakerConfig::default()).expect("config")
}

fn matcher_with_clock(clock: Arc<ManualClock>, idle_ttl_ms: u64) -> Matchmaker {
    let config = MatchmakerConfig {
        idle_ttl_ms,
        abandoned_ttl_ms: idle_ttl_ms.saturating_mul(3),
        quick_match_size: 4,
        default_max_players: 6,
    };
    Matchmaker::with_clock(config, clock).expect("config")
}

#[test]
fn room_code_parses_four_letters_case_insensitively() {
    let code = RoomCode::parse("abCq").unwrap();
    assert_eq!(code.as_str(), "ABCQ");
    assert_eq!(
        RoomCode::parse("AB").unwrap_err(),
        MatchmakerError::InvalidRoomCode
    );
    assert_eq!(
        RoomCode::parse("AB12").unwrap_err(),
        MatchmakerError::InvalidRoomCode
    );
}

#[test]
fn create_lookup_and_join_private_invite_room() {
    let mm = matcher();
    let host = PlayerId(1);
    let guest = PlayerId(2);
    let room = mm.create_private_room(host, 4).unwrap();
    assert_eq!(room.visibility, Visibility::Private);
    assert_eq!(room.players, vec![host]);
    assert_eq!(room.code.as_str().len(), 4);

    let looked = mm.lookup(room.code).expect("live room");
    assert_eq!(looked.code, room.code);

    let joined = mm.join(room.code, guest).unwrap();
    assert_eq!(joined.players, vec![host, guest]);
    assert_eq!(joined.open_seats, 2);

    let again = mm.join(room.code, guest).unwrap();
    assert_eq!(again.players, vec![host, guest]);
}

#[test]
fn private_rooms_stay_out_of_the_lobby_directory() {
    let mm = matcher();
    mm.create_private_room(PlayerId(1), 4).unwrap();
    let public = mm.create_public_room(PlayerId(2), 4).unwrap();
    let lobby = mm.list_public_lobbies();
    assert_eq!(lobby.len(), 1);
    assert_eq!(lobby[0].code, public.code);
}

#[test]
fn full_room_rejects_another_join() {
    let mm = matcher();
    let room = mm.create_private_room(PlayerId(1), 2).unwrap();
    mm.join(room.code, PlayerId(2)).unwrap();
    let err = mm.join(room.code, PlayerId(3)).unwrap_err();
    assert_eq!(err, MatchmakerError::RoomFull);
}

#[test]
fn player_cannot_sit_in_two_rooms() {
    let mm = matcher();
    let a = mm.create_private_room(PlayerId(1), 4).unwrap();
    let b = mm.create_private_room(PlayerId(2), 4).unwrap();
    let err = mm.join(b.code, PlayerId(1)).unwrap_err();
    assert_eq!(err, MatchmakerError::AlreadyInRoom);
    assert_eq!(mm.lookup(a.code).unwrap().players, vec![PlayerId(1)]);
}

#[test]
fn leave_transfers_host_and_empty_room_disappears() {
    let mm = matcher();
    let room = mm.create_private_room(PlayerId(1), 4).unwrap();
    mm.join(room.code, PlayerId(2)).unwrap();
    mm.leave(room.code, PlayerId(1)).unwrap();
    let after = mm.lookup(room.code).unwrap();
    assert_eq!(after.host, PlayerId(2));
    mm.leave(room.code, PlayerId(2)).unwrap();
    assert!(mm.lookup(room.code).is_none());
}

#[test]
fn host_starts_lobby_and_directory_drops_the_table() {
    let mm = matcher();
    let room = mm.create_public_room(PlayerId(1), 4).unwrap();
    mm.join(room.code, PlayerId(2)).unwrap();
    let started = mm.start(room.code, PlayerId(1)).unwrap();
    assert_eq!(started.phase, RoomPhase::InProgress);
    assert!(mm.list_public_lobbies().is_empty());
    let err = mm.join(room.code, PlayerId(3)).unwrap_err();
    assert_eq!(err, MatchmakerError::RoomNotJoinable);
}

#[test]
fn idle_lobby_is_evicted_after_ttl() {
    let clock = Arc::new(ManualClock::new(0));
    let mm = matcher_with_clock(Arc::clone(&clock), 1_000);
    let room = mm.create_private_room(PlayerId(1), 4).unwrap();
    clock.advance(999);
    assert_eq!(mm.evict_idle(), 0);
    assert!(mm.lookup(room.code).is_some());
    clock.advance(1);
    assert_eq!(mm.evict_idle(), 1);
    assert!(mm.lookup(room.code).is_none());
    assert_eq!(mm.evict_idle(), 0);
}

#[test]
fn heartbeat_keeps_a_lobby_alive() {
    let clock = Arc::new(ManualClock::new(0));
    let mm = matcher_with_clock(Arc::clone(&clock), 1_000);
    let room = mm.create_private_room(PlayerId(1), 4).unwrap();
    clock.advance(800);
    mm.heartbeat(room.code).unwrap();
    clock.advance(800);
    assert_eq!(mm.evict_idle(), 0);
    assert!(mm.lookup(room.code).is_some());
}

#[test]
fn quick_match_fills_an_open_public_lobby_before_queueing() {
    let mm = matcher();
    let hosted = mm.create_public_room(PlayerId(1), 4).unwrap();
    match mm.quick_match(PlayerId(2)).unwrap() {
        QuickMatchOutcome::Seated(view) => {
            assert_eq!(view.code, hosted.code);
            assert!(view.players.contains(&PlayerId(2)));
        }
        QuickMatchOutcome::Waiting => panic!("open public lobby should seat the player"),
    }
}

#[test]
fn quick_match_queue_forms_a_public_room_at_table_size() {
    let mm = matcher();
    for id in 1..=3 {
        assert_eq!(
            mm.quick_match(PlayerId(id)).unwrap(),
            QuickMatchOutcome::Waiting
        );
    }
    let fourth = mm.quick_match(PlayerId(4)).unwrap();
    let QuickMatchOutcome::Seated(view) = fourth else {
        panic!("fourth waiter should form a table");
    };
    assert_eq!(view.visibility, Visibility::Public);
    assert_eq!(view.players.len(), 4);
    for id in 1..=3 {
        match mm.poll_quick_match(PlayerId(id)).unwrap() {
            QuickMatchOutcome::Seated(seated) => assert_eq!(seated.code, view.code),
            QuickMatchOutcome::Waiting => panic!("waiter {id} should be seated"),
        }
    }
    assert_eq!(mm.stats().queued, 0);
}

#[test]
fn cancel_quick_match_is_idempotent_until_the_player_requeues() {
    let mm = matcher();
    assert_eq!(
        mm.quick_match(PlayerId(9)).unwrap(),
        QuickMatchOutcome::Waiting
    );
    mm.cancel_quick_match(PlayerId(9)).unwrap();
    assert_eq!(
        mm.poll_quick_match(PlayerId(9)).unwrap_err(),
        MatchmakerError::NotQueued
    );
    assert_eq!(
        mm.quick_match(PlayerId(9)).unwrap(),
        QuickMatchOutcome::Waiting
    );
}

#[test]
fn lookup_str_accepts_lowercase_invite_codes() {
    let mm = matcher();
    let room = mm.create_private_room(PlayerId(1), 4).unwrap();
    let lower = room.code.as_str().to_ascii_lowercase();
    let found = mm.lookup_str(&lower).unwrap().unwrap();
    assert_eq!(found.code, room.code);
}

#[test]
fn sweeper_evicts_idle_rooms() {
    let clock = Arc::new(ManualClock::new(0));
    let mm = matcher_with_clock(Arc::clone(&clock), 10);
    let room = mm.create_private_room(PlayerId(1), 4).unwrap();
    let sweeper = mm.spawn_sweeper(Duration::from_millis(5));
    clock.advance(10);
    let mut gone = false;
    for _ in 0..50 {
        if mm.lookup(room.code).is_none() {
            gone = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    sweeper.stop();
    assert!(gone, "sweeper should evict the idle room");
}
