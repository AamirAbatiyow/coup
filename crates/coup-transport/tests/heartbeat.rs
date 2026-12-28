mod common;

use std::time::Duration;

use coup_transport::{InboundEvent, LeaveReason, Transport, TransportConfig};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn silent_client_is_closed_after_pong_timeout_and_grace() {
    let mut config = TransportConfig::for_tests();
    config.ping_interval = Duration::from_millis(50);
    config.pong_timeout = Duration::from_millis(50);
    config.disconnect_grace = Duration::from_millis(80);

    let mut bound = Transport::bind(config).await.expect("bind");
    let addr = bound.local_addr();

    let client = common::connect(addr, None).await;
    let id = wait_joined(&mut bound.events).await;
    let _hold = client;

    let reason = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match bound.events.recv().await {
                Some(InboundEvent::Left {
                    client: got,
                    reason,
                }) if got == id => return reason,
                Some(_) => continue,
                None => panic!("event stream closed"),
            }
        }
    })
    .await
    .expect("heartbeat timeout");
    assert_eq!(reason, LeaveReason::HeartbeatTimeout);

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
