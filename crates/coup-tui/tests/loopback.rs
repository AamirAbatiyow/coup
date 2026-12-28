use std::net::SocketAddr;
use std::time::Duration;

use coup_tui::engine::Command;
use coup_tui::host;
use coup_tui::protocol::{ClientMessage, ServerMessage};
use coup_tui::session::OnlineClient;

#[tokio::test]
async fn two_clients_create_join_and_take_income() {
    let bound = host::serve(SocketAddr::from(([127, 0, 0, 1], 0)), 15)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    let http = format!("http://{bound}");
    let ws = format!("ws://{bound}/ws");

    let mut host_client = OnlineClient::new(http.clone(), ws.clone());
    let ticket = host_client.create_room("Aamir").await.unwrap();
    assert_eq!(ticket.room_code.len(), 4);
    let opened = host_client.connect(&ticket).await.unwrap();
    assert!(opened
        .iter()
        .any(|message| matches!(message, ServerMessage::Welcome { .. })));

    let mut guest = OnlineClient::new(http, ws);
    let guest_ticket = guest.join_room(&ticket.room_code, "Mira").await.unwrap();
    guest.connect(&guest_ticket).await.unwrap();

    host_client.send(&ClientMessage::Start).await.unwrap();

    let mut snapshot = None;
    for _ in 0..20 {
        match tokio::time::timeout(Duration::from_secs(1), host_client.recv()).await {
            Ok(Ok(ServerMessage::Snapshot { snapshot: next })) => {
                if next.started {
                    snapshot = Some(next);
                    break;
                }
            }
            Ok(Ok(_)) => {}
            other => panic!("host did not receive a started snapshot: {other:?}"),
        }
    }
    let snapshot = snapshot.expect("started snapshot");
    let actor = snapshot.actor_id.clone().unwrap();
    let acting = if actor == ticket.player_id {
        &mut host_client
    } else {
        &mut guest
    };
    acting
        .send(&ClientMessage::Command {
            command_id: "income-1".into(),
            command: Command::Income,
        })
        .await
        .unwrap();

    let mut saw_income = false;
    for _ in 0..20 {
        match tokio::time::timeout(Duration::from_secs(1), host_client.recv()).await {
            Ok(Ok(ServerMessage::Snapshot { snapshot })) => {
                if snapshot.log.iter().any(|line| line.contains("Income")) {
                    saw_income = true;
                    let raw = serde_json::to_string(&snapshot).unwrap();
                    assert!(!raw.contains("\"exchangeDrawn\":[{"));
                    break;
                }
            }
            Ok(Ok(_)) => {}
            other => panic!("missing income snapshot: {other:?}"),
        }
    }
    assert!(saw_income);
}
