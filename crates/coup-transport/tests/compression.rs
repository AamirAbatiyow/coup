mod common;

use std::time::Duration;

use coup_transport::{CompressionPolicy, InboundEvent, Transport, TransportConfig};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn compression_threshold_skips_small_frames_and_shrinks_large_ones() {
    let mut config = TransportConfig::for_tests();
    config.compression = CompressionPolicy::PerMessage { min_bytes: 64 };
    config.ping_interval = Duration::from_secs(30);
    config.pong_timeout = Duration::from_secs(30);
    config.disconnect_grace = Duration::from_secs(30);

    let mut bound = Transport::bind(config.clone()).await.expect("bind");
    let addr = bound.local_addr();
    let transport = bound.transport.clone();

    let mut client = common::connect(addr, None).await;
    let id = wait_joined(&mut bound.events).await;

    transport
        .try_send(id, b"hi".as_slice())
        .expect("small send");
    let small = common::recv_raw_binary(&mut client.ws).await;
    assert_eq!(small[0], 0);
    assert_eq!(&small[1..], b"hi");

    let large = vec![1u8; 4096];
    transport.try_send(id, large.clone()).expect("large send");
    let compressed = common::recv_raw_binary(&mut client.ws).await;
    assert_eq!(compressed[0], 1);
    assert!(compressed.len() < large.len());
    let decoded = coup_transport::decode_payload(config.compression, &compressed, 8192).unwrap();
    assert_eq!(&decoded[..], large.as_slice());

    common::send_payload(&mut client.ws, config.compression, b"from-client").await;
    let inbound = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match bound.events.recv().await {
                Some(InboundEvent::Payload { client: got, bytes }) if got == id => return bytes,
                Some(_) => continue,
                None => panic!("event stream closed"),
            }
        }
    })
    .await
    .expect("inbound payload");
    assert_eq!(&inbound[..], b"from-client");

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
