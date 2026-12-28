mod common;

use std::time::Duration;

use coup_transport::{InboundEvent, Transport, TransportConfig};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnect_inside_grace_keeps_the_same_client() {
    let mut config = TransportConfig::for_tests();
    config.disconnect_grace = Duration::from_millis(400);
    config.ping_interval = Duration::from_secs(30);
    config.pong_timeout = Duration::from_secs(30);

    let mut bound = Transport::bind(config).await.expect("bind");
    let addr = bound.local_addr();

    let first = common::connect(addr, None).await;
    let client = wait_joined(&mut bound.events).await;
    assert_eq!(client.get(), first.client_id);
    let session = first.session.clone();
    drop(first);

    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(
        !saw_left(&mut bound.events, Duration::from_millis(20)).await,
        "grace expired too early"
    );

    let resumed = common::connect(addr, Some(&session)).await;
    assert!(resumed.resumed);
    assert_eq!(resumed.client_id, client.get());

    let joined = wait_joined(&mut bound.events).await;
    assert_eq!(joined, client);
    assert!(
        !saw_left(&mut bound.events, Duration::from_millis(50)).await,
        "resume emitted Left"
    );

    bound.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnect_after_grace_is_a_new_session() {
    let mut config = TransportConfig::for_tests();
    config.disconnect_grace = Duration::from_millis(150);
    config.ping_interval = Duration::from_secs(30);
    config.pong_timeout = Duration::from_secs(30);

    let mut bound = Transport::bind(config.clone()).await.expect("bind");
    let addr = bound.local_addr();
    let transport = bound.transport.clone();

    let first = common::connect(addr, None).await;
    let client = wait_joined(&mut bound.events).await;
    let session = first.session.clone();
    drop(first);

    let left = wait_left(&mut bound.events, client).await;
    assert_eq!(left, coup_transport::LeaveReason::GraceExpired);
    assert!(transport.client_ids().is_empty());

    let again = common::connect(addr, Some(&session)).await;
    assert!(!again.resumed);
    assert_ne!(again.client_id, client.get());
    let new_client = wait_joined(&mut bound.events).await;
    assert_eq!(new_client.get(), again.client_id);

    bound.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delayed_pong_inside_grace_keeps_session_alive() {
    let mut config = TransportConfig::for_tests();
    config.ping_interval = Duration::from_millis(60);
    config.pong_timeout = Duration::from_millis(60);
    config.disconnect_grace = Duration::from_millis(250);

    let mut bound = Transport::bind(config).await.expect("bind");
    let addr = bound.local_addr();

    let mut client = common::connect(addr, None).await;
    let id = wait_joined(&mut bound.events).await;

    tokio::time::sleep(Duration::from_millis(40)).await;
    common::poll_once(&mut client.ws).await;

    tokio::time::sleep(Duration::from_millis(80)).await;
    common::poll_once(&mut client.ws).await;
    assert!(
        !saw_left_for(&mut bound.events, id, Duration::from_millis(20)).await,
        "jitter grace dropped a live client"
    );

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

async fn wait_left(
    events: &mut coup_transport::EventStream,
    client: coup_transport::ClientId,
) -> coup_transport::LeaveReason {
    loop {
        match tokio::time::timeout(Duration::from_secs(2), events.recv())
            .await
            .expect("left timeout")
        {
            Some(InboundEvent::Left {
                client: got,
                reason,
            }) if got == client => return reason,
            Some(_) => continue,
            None => panic!("event stream closed"),
        }
    }
}

async fn saw_left(events: &mut coup_transport::EventStream, wait: Duration) -> bool {
    matches!(
        tokio::time::timeout(wait, events.recv()).await,
        Ok(Some(InboundEvent::Left { .. }))
    )
}

async fn saw_left_for(
    events: &mut coup_transport::EventStream,
    client: coup_transport::ClientId,
    wait: Duration,
) -> bool {
    matches!(
        tokio::time::timeout(wait, events.recv()).await,
        Ok(Some(InboundEvent::Left { client: got, .. })) if got == client
    )
}
