mod common;

use std::time::{Duration, Instant};

use coup_transport::{InboundEvent, OverflowPolicy, SendError, Transport, TransportConfig};
use tokio::sync::mpsc;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_consumer_does_not_stall_broadcast_or_fast_peer() {
    let mut config = TransportConfig::for_tests();
    config.overflow = OverflowPolicy::Reject;
    config.send_queue_capacity = 8;
    config.ping_interval = Duration::from_secs(30);
    config.pong_timeout = Duration::from_secs(30);
    config.disconnect_grace = Duration::from_secs(30);

    let mut bound = Transport::bind(config.clone()).await.expect("bind");
    let addr = bound.local_addr();
    let transport = bound.transport.clone();

    let mut fast = common::connect(addr, None).await;
    let slow = common::connect(addr, None).await;

    let _ = wait_joined(&mut bound.events).await;
    let _ = wait_joined(&mut bound.events).await;
    let fast_id = coup_transport::ClientId::from_raw(fast.client_id);
    let slow_id = coup_transport::ClientId::from_raw(slow.client_id);
    assert_ne!(fast_id, slow_id);

    let (fast_rx_tx, mut fast_rx) = mpsc::unbounded_channel();
    let policy = config.compression;
    let max_payload = config.max_payload_bytes;
    tokio::spawn(async move {
        loop {
            let payload = common::recv_payload(&mut fast.ws, policy, max_payload).await;
            if fast_rx_tx.send(payload).is_err() {
                break;
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(20)).await;

    let payload = vec![9u8; 32 * 1024];
    let start = Instant::now();
    let mut saw_full = false;
    for i in 0..120 {
        let report = transport.try_broadcast(payload.clone());
        if report
            .rejected
            .iter()
            .any(|(id, err)| *id == slow_id && *err == SendError::QueueFull(slow_id))
        {
            saw_full = true;
        }
        assert!(
            report.delivered.contains(&fast_id)
                || report
                    .rejected
                    .iter()
                    .any(|(id, err)| *id == fast_id && *err == SendError::QueueFull(fast_id)),
            "fast client disappeared from broadcast"
        );
        if i % 8 == 0 {
            tokio::task::yield_now().await;
        }
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(500),
        "broadcast stalled for {elapsed:?}"
    );
    assert!(saw_full, "slow consumer never filled its bounded queue");
    assert!(
        transport.queue_len(slow_id).unwrap_or(0) <= config.send_queue_capacity,
        "slow queue grew past capacity"
    );

    let mut received = 0usize;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && received < 4 {
        if let Ok(Some(_)) = tokio::time::timeout(Duration::from_millis(200), fast_rx.recv()).await
        {
            received += 1;
        }
    }
    assert!(received >= 4, "fast client received {received} payloads");

    let drain_deadline = Instant::now() + Duration::from_secs(1);
    while Instant::now() < drain_deadline && transport.queue_len(fast_id).unwrap_or(0) > 0 {
        tokio::task::yield_now().await;
    }
    let later = Instant::now();
    let report = transport.try_broadcast(payload);
    assert!(later.elapsed() < Duration::from_millis(50));
    assert!(report.delivered.contains(&fast_id));

    bound.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disconnect_policy_drops_only_the_slow_consumer() {
    let mut config = TransportConfig::for_tests();
    config.overflow = OverflowPolicy::Disconnect;
    config.send_queue_capacity = 8;
    config.ping_interval = Duration::from_secs(30);
    config.pong_timeout = Duration::from_secs(30);
    config.disconnect_grace = Duration::from_secs(30);

    let mut bound = Transport::bind(config.clone()).await.expect("bind");
    let addr = bound.local_addr();
    let transport = bound.transport.clone();

    let mut fast = common::connect(addr, None).await;
    let slow = common::connect(addr, None).await;
    let _ = wait_joined(&mut bound.events).await;
    let _ = wait_joined(&mut bound.events).await;
    let fast_id = coup_transport::ClientId::from_raw(fast.client_id);
    let slow_id = coup_transport::ClientId::from_raw(slow.client_id);
    let _hold_slow = slow;

    let policy = config.compression;
    let max_payload = config.max_payload_bytes;
    let reader = tokio::spawn(async move {
        let mut count = 0usize;
        while count < 3 {
            let _ = common::recv_payload(&mut fast.ws, policy, max_payload).await;
            count += 1;
        }
        count
    });
    tokio::time::sleep(Duration::from_millis(20)).await;

    let payload = vec![3u8; 32 * 1024];
    let start = Instant::now();
    let mut slow_gone = false;
    for i in 0..120 {
        let send_started = Instant::now();
        let slow_result = transport.try_send(slow_id, payload.clone());
        if i % 16 == 0 {
            let fast_started = Instant::now();
            let _ = transport.try_send(fast_id, payload.clone());
            assert!(
                fast_started.elapsed() < Duration::from_millis(20),
                "fast try_send waited on socket IO"
            );
        }
        assert!(
            send_started.elapsed() < Duration::from_millis(20),
            "try_send waited on socket IO"
        );
        if matches!(
            slow_result,
            Err(SendError::UnknownClient(_))
                | Err(SendError::Closed(_))
                | Err(SendError::QueueFull(_))
        ) {
            slow_gone = true;
        }
        tokio::task::yield_now().await;
        if slow_gone && transport.queue_len(slow_id).is_none() {
            break;
        }
    }
    assert!(start.elapsed() < Duration::from_millis(500));
    assert!(slow_gone, "slow consumer never hit backpressure");

    let left = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match bound.events.recv().await {
                Some(InboundEvent::Left { client, reason }) if client == slow_id => {
                    return reason;
                }
                Some(_) => continue,
                None => panic!("event stream closed"),
            }
        }
    })
    .await
    .expect("slow consumer was not disconnected");
    assert_eq!(left, coup_transport::LeaveReason::SlowConsumer);

    for _ in 0..3 {
        transport
            .try_send(fast_id, payload.clone())
            .expect("fast client still accepts sends");
    }
    let delivered = reader.await.expect("fast reader");
    assert_eq!(delivered, 3);

    bound.shutdown().await;
}

async fn wait_joined(events: &mut coup_transport::EventStream) -> coup_transport::ClientId {
    loop {
        match tokio::time::timeout(Duration::from_secs(2), events.recv())
            .await
            .expect("join timeout")
        {
            Some(InboundEvent::Joined { client, .. }) => return client,
            Some(_) => continue,
            None => panic!("event stream closed"),
        }
    }
}
