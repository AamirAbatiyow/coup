use coup_cluster::{
    ClusterError, ClusterSim, Fence, LeasePhase, NodeId, RoomId, Route, SubmitResult,
};

fn payload(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

fn log_text(log: &[Vec<u8>]) -> Vec<String> {
    log.iter()
        .map(|entry| String::from_utf8(entry.clone()).unwrap())
        .collect()
}

#[test]
fn consistent_hash_places_new_rooms_and_spreads_load() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    let mut owners = std::collections::BTreeMap::new();
    for i in 0..60 {
        let room = format!("R{i:02}");
        sim.submit("n1", &room, 1, &payload("open")).unwrap();
        let owner = sim.owner_of(&room).unwrap().expect("room claimed");
        owners.entry(owner).or_insert(0usize);
        *owners
            .get_mut(&sim.owner_of(&room).unwrap().unwrap())
            .unwrap() += 1;
    }
    assert_eq!(
        owners.len(),
        3,
        "rooms should land on every node: {owners:?}"
    );
    for count in owners.values() {
        assert!(
            *count >= 8,
            "hash ring should not pin every room on one node"
        );
    }
}

#[test]
fn sticky_routing_keeps_a_live_room_on_its_owner() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n2", "TABLE", 1, &payload("join")).unwrap();
    let owner = sim.owner_of("TABLE").unwrap().unwrap();
    for (idx, via) in ["n1", "n2", "n3"].into_iter().enumerate() {
        let route = sim
            .node(via)
            .unwrap()
            .resolve(&RoomId::new("TABLE"))
            .unwrap();
        match route {
            Route::Local { .. } => assert_eq!(via, owner.as_str()),
            Route::Remote { node, .. } => {
                assert_eq!(node, owner);
                assert_ne!(via, owner.as_str());
            }
            other => panic!("expected sticky route, got {other:?}"),
        }
        sim.submit(via, "TABLE", 10 + idx as u64, &payload(via))
            .unwrap();
    }
    let log = sim
        .log_on(owner.as_str(), "TABLE")
        .unwrap()
        .expect("owner holds the room");
    assert_eq!(log.len(), 4);
    for id in sim.node_ids() {
        if id != owner {
            assert!(sim.log_on(id.as_str(), "TABLE").unwrap().is_none());
        }
    }
}

#[test]
fn cross_node_commands_forward_over_pubsub() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "FWD1", 1, &payload("create")).unwrap();
    let owner = sim.owner_of("FWD1").unwrap().unwrap();
    let via = sim.node_ids().into_iter().find(|id| id != &owner).unwrap();
    let result = sim
        .submit(via.as_str(), "FWD1", 2, &payload("from-peer"))
        .unwrap();
    match result {
        SubmitResult::Applied { log_len, .. } | SubmitResult::Duplicate { log_len, .. } => {
            assert_eq!(log_len, 2);
        }
        SubmitResult::Forwarded { .. } => panic!("simulator should wait for the owner ack"),
    }
    let log = sim.log_on(owner.as_str(), "FWD1").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["create", "from-peer"]);
}

#[test]
fn duplicate_command_ids_are_idempotent() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    let first = sim.submit("n1", "IDEM", 7, &payload("once")).unwrap();
    let second = sim.submit("n3", "IDEM", 7, &payload("once")).unwrap();
    match first {
        SubmitResult::Applied { log_len, .. } => assert_eq!(log_len, 1),
        other => panic!("first apply should write, got {other:?}"),
    }
    match second {
        SubmitResult::Duplicate { log_len, .. } => assert_eq!(log_len, 1),
        other => panic!("retry must not append a second copy, got {other:?}"),
    }
    let owner = sim.owner_of("IDEM").unwrap().unwrap();
    let log = sim.log_on(owner.as_str(), "IDEM").unwrap().unwrap();
    assert_eq!(log.len(), 1);
}

#[test]
fn claim_is_idempotent_for_the_owner() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "CLAIM", 1, &payload("a")).unwrap();
    let owner = sim.owner_of("CLAIM").unwrap().unwrap();
    let first = sim.claim(owner.as_str(), "CLAIM").unwrap();
    let second = sim.claim(owner.as_str(), "CLAIM").unwrap();
    assert_eq!(first.owner, second.owner);
    assert_eq!(first.fence, second.fence);
    assert_eq!(first.epoch, second.epoch);
}

#[test]
fn graceful_handoff_moves_log_and_bumps_fence() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "MOVE", 1, &payload("one")).unwrap();
    sim.submit("n2", "MOVE", 2, &payload("two")).unwrap();
    let from = sim.owner_of("MOVE").unwrap().unwrap();
    let to = sim.node_ids().into_iter().find(|id| id != &from).unwrap();
    let before = sim.lease("MOVE").unwrap().unwrap();
    sim.handoff("MOVE", from.as_str(), to.as_str()).unwrap();
    let after = sim.lease("MOVE").unwrap().unwrap();
    assert_eq!(after.owner, to);
    assert!(after.fence.0 > before.fence.0);
    assert!(matches!(after.phase, LeasePhase::Active));
    assert!(sim.log_on(from.as_str(), "MOVE").unwrap().is_none());
    let log = sim.log_on(to.as_str(), "MOVE").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["one", "two"]);

    sim.handoff("MOVE", from.as_str(), to.as_str()).unwrap();
    sim.submit("n1", "MOVE", 3, &payload("three")).unwrap();
    let log = sim.log_on(to.as_str(), "MOVE").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["one", "two", "three"]);
}

#[test]
fn crashed_owner_is_reclaimed_from_snapshot() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "SNAP", 1, &payload("keep-me")).unwrap();
    let owner = sim.owner_of("SNAP").unwrap().unwrap();
    sim.crash(owner.as_str()).unwrap();
    sim.pump().unwrap();
    sim.submit("n1", "SNAP", 2, &payload("after-crash"))
        .unwrap();
    let new_owner = sim.owner_of("SNAP").unwrap().unwrap();
    assert_ne!(new_owner, owner);
    let lease = sim.lease("SNAP").unwrap().unwrap();
    assert!(lease.fence.0 >= 2);
    let log = sim.log_on(new_owner.as_str(), "SNAP").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["keep-me", "after-crash"]);
}

#[test]
fn killed_owner_is_reclaimed_after_heartbeat_ttl() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n2", "TTL1", 1, &payload("alive")).unwrap();
    let owner = sim.owner_of("TTL1").unwrap().unwrap();
    sim.kill(owner.as_str()).unwrap();
    sim.advance(3_000).unwrap();
    let via = sim
        .node_ids()
        .into_iter()
        .find(|id| id.as_str() != owner.as_str())
        .unwrap();
    sim.submit(via.as_str(), "TTL1", 2, &payload("failover"))
        .unwrap();
    let new_owner = sim.owner_of("TTL1").unwrap().unwrap();
    assert_ne!(new_owner, owner);
    let log = sim.log_on(new_owner.as_str(), "TTL1").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["alive", "failover"]);
}

#[test]
fn minority_partition_fences_and_majority_takes_over() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "BRAIN", 1, &payload("before")).unwrap();
    let owner = sim.owner_of("BRAIN").unwrap().unwrap();
    let old_fence = sim.lease("BRAIN").unwrap().unwrap().fence;

    sim.isolate(owner.as_str()).unwrap();
    sim.node(owner.as_str()).unwrap().poll().unwrap();
    assert!(sim.node(owner.as_str()).unwrap().is_fenced());
    let isolated_write = sim.node(owner.as_str()).unwrap().submit(
        &RoomId::new("BRAIN"),
        2,
        payload("from-minority"),
    );
    assert!(matches!(
        isolated_write,
        Err(ClusterError::SplitBrain { .. })
    ));

    sim.advance(3_000).unwrap();
    let majority = sim.node_ids().into_iter().find(|id| id != &owner).unwrap();
    sim.submit(majority.as_str(), "BRAIN", 3, &payload("from-majority"))
        .unwrap();
    let new_lease = sim.lease("BRAIN").unwrap().unwrap();
    assert_ne!(new_lease.owner, owner);
    assert!(new_lease.fence.0 > old_fence.0);

    sim.heal(owner.as_str()).unwrap();
    sim.pump().unwrap();
    let stale = sim.node(owner.as_str()).unwrap().force_apply(
        &RoomId::new("BRAIN"),
        old_fence,
        4,
        payload("stale"),
    );
    assert!(
        matches!(
            stale,
            Err(ClusterError::StaleFence { .. })
                | Err(ClusterError::UnknownRoom { .. })
                | Err(ClusterError::NotOwner { .. })
                | Err(ClusterError::SplitBrain { .. })
        ),
        "stale owner must not write after fence bump, got {stale:?}"
    );
    let log = sim
        .log_on(new_lease.owner.as_str(), "BRAIN")
        .unwrap()
        .unwrap();
    assert_eq!(log_text(&log), vec!["before", "from-majority"]);
}

#[test]
fn adding_a_node_keeps_rooms_sticky_until_rebalance() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "STAY", 1, &payload("here")).unwrap();
    let owner = sim.owner_of("STAY").unwrap().unwrap();
    sim.add_node("n4").unwrap();
    sim.pump().unwrap();
    assert_eq!(sim.owner_of("STAY").unwrap().unwrap(), owner);
    sim.submit("n4", "STAY", 2, &payload("still-here")).unwrap();
    assert_eq!(sim.owner_of("STAY").unwrap().unwrap(), owner);

    sim.node(owner.as_str()).unwrap().rebalance().unwrap();
    sim.pump().unwrap();
    let after = sim.owner_of("STAY").unwrap().unwrap();
    let log_owner = after.clone();
    let log = sim.log_on(log_owner.as_str(), "STAY").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["here", "still-here"]);
}

#[test]
fn restarted_owner_restores_room_from_snapshot_before_lease_loss() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    sim.submit("n1", "RST1", 1, &payload("persist")).unwrap();
    let owner = sim.owner_of("RST1").unwrap().unwrap();
    let fence = sim.lease("RST1").unwrap().unwrap().fence;
    sim.restart(owner.as_str()).unwrap();
    sim.pump().unwrap();
    // Leave removes membership immediately, so another node may reclaim.
    // The snapshot must still be intact on whoever owns the room.
    let current = sim.owner_of("RST1").unwrap().unwrap();
    let log = sim.log_on(current.as_str(), "RST1").unwrap();
    if log.is_none() {
        sim.submit("n1", "RST1", 2, &payload("touch")).unwrap();
    }
    let current = sim.owner_of("RST1").unwrap().unwrap();
    let log = sim.log_on(current.as_str(), "RST1").unwrap().unwrap();
    assert!(log_text(&log).contains(&"persist".to_string()));
    let new_fence = sim.lease("RST1").unwrap().unwrap().fence;
    assert!(new_fence.0 >= fence.0);
}

#[test]
fn two_nodes_cannot_hold_the_same_room_log() {
    let mut sim = ClusterSim::boot(&["n1", "n2", "n3"]).unwrap();
    for i in 0..20 {
        let room = format!("X{i:02}");
        sim.submit("n1", &room, 1, &payload("x")).unwrap();
        sim.submit("n2", &room, 2, &payload("y")).unwrap();
    }
    for i in 0..20 {
        let room = format!("X{i:02}");
        let holders: Vec<_> = sim
            .node_ids()
            .into_iter()
            .filter(|id| sim.log_on(id.as_str(), &room).unwrap().is_some())
            .collect();
        assert_eq!(holders.len(), 1, "room {room} held by {holders:?}");
        assert_eq!(holders[0], sim.owner_of(&room).unwrap().unwrap());
    }
}

#[test]
fn handoff_offer_is_safe_to_repeat() {
    let mut sim = ClusterSim::boot(&["a", "b", "c"]).unwrap();
    sim.submit("a", "HOFF", 1, &payload("z")).unwrap();
    let from = sim.owner_of("HOFF").unwrap().unwrap();
    let to = if from.as_str() == "a" {
        NodeId::new("b")
    } else {
        NodeId::new("a")
    };
    sim.handoff("HOFF", from.as_str(), to.as_str()).unwrap();
    sim.node(from.as_str())
        .unwrap()
        .handoff(&RoomId::new("HOFF"), &to)
        .unwrap();
    sim.pump().unwrap();
    assert_eq!(sim.owner_of("HOFF").unwrap().unwrap(), to);
    let log = sim.log_on(to.as_str(), "HOFF").unwrap().unwrap();
    assert_eq!(log_text(&log), vec!["z"]);
}

#[test]
fn fence_type_orders_stale_tokens_below_current() {
    assert!(Fence(1) < Fence(2));
}
