use std::io::{stdout, Stdout};
use std::net::SocketAddr;
use std::time::Duration;

use coup_tui::app::{App, Intent, Mode};
use coup_tui::host;
use coup_tui::protocol::{ClientMessage, ServerMessage};
use coup_tui::session::{command_id, derive_endpoints, OnlineClient};
use coup_tui::ui::draw;
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

struct Args {
    host: bool,
    offline: bool,
    bots: usize,
    name: Option<String>,
    url: String,
    seed: u64,
    port: u16,
}

fn parse_args() -> Args {
    let mut args = Args {
        host: false,
        offline: false,
        bots: 3,
        name: None,
        url: "ws://127.0.0.1:3456/ws".into(),
        seed: 7,
        port: 3456,
    };
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "host" | "--host" => args.host = true,
            "--offline" => args.offline = true,
            "--bots" => {
                if let Some(value) = iter.next() {
                    args.bots = value.parse().unwrap_or(3);
                }
            }
            "--name" => args.name = iter.next(),
            "--url" => {
                if let Some(value) = iter.next() {
                    args.url = value;
                }
            }
            "--seed" => {
                if let Some(value) = iter.next() {
                    args.seed = value.parse().unwrap_or(7);
                }
            }
            "--port" => {
                if let Some(value) = iter.next() {
                    args.port = value.parse().unwrap_or(3456);
                }
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            _ => {}
        }
    }
    args
}

fn print_help() {
    println!(
        "coup-tui                 open the table menu
coup-tui --offline       play locally against bots
coup-tui --url ws://host:3456/ws
coup-tui host --port 3456"
    );
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args();
    if args.host {
        let addr: SocketAddr = format!("0.0.0.0:{}", args.port).parse()?;
        let bound = host::serve(addr, args.seed).await?;
        println!("Coup host listening on {bound}");
        println!("Browser and terminal clients use http://{bound} and ws://{bound}/ws");
        loop {
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    }

    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = run(&mut terminal, args).await;
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

async fn run(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    args: Args,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    if let Some(name) = args.name {
        app.name = name;
    }
    if args.offline {
        app.mode = Mode::Local;
        app.start_offline(args.bots, args.seed)?;
    }
    let (http, ws) = derive_endpoints(&args.url)?;
    let mut online = OnlineClient::new(http, ws);
    let mut ticket = None;

    loop {
        terminal.draw(|frame| draw(frame, &app))?;
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match app.handle_key(key) {
                    Intent::Quit => break,
                    Intent::StartOffline => {
                        if let Err(error) = app.start_offline(args.bots, args.seed) {
                            app.error = error;
                        }
                    }
                    Intent::CreateOnline => match online.create_room(&app.name).await {
                        Ok(created) => {
                            ticket = Some(created.clone());
                            connect_and_apply(&mut app, &mut online, &created).await;
                        }
                        Err(error) => app.error = error,
                    },
                    Intent::JoinOnline => match online.join_room(&app.room_code, &app.name).await {
                        Ok(joined) => {
                            ticket = Some(joined.clone());
                            connect_and_apply(&mut app, &mut online, &joined).await;
                        }
                        Err(error) => app.error = error,
                    },
                    Intent::HostStart => {
                        let _ = online.send(&ClientMessage::Start).await;
                    }
                    Intent::HostAddBot => {
                        let _ = online.send(&ClientMessage::AddBot).await;
                    }
                    Intent::HostRematch => {
                        if app.local.is_some() {
                            let _ = app.start_offline(args.bots, args.seed.wrapping_add(1));
                        } else {
                            let _ = online.send(&ClientMessage::Rematch).await;
                        }
                    }
                    Intent::Command(command) => {
                        let id = app.pending_command_id.clone().unwrap_or_else(command_id);
                        if let Err(error) = online
                            .send(&ClientMessage::Command {
                                command_id: id,
                                command,
                            })
                            .await
                        {
                            app.error = error;
                        }
                    }
                    Intent::None => {}
                }
            }
        }
        if ticket.is_some() {
            if let Ok(Ok(message)) =
                tokio::time::timeout(Duration::from_millis(1), online.recv()).await
            {
                apply_server(&mut app, message);
            }
        }
    }
    Ok(())
}

async fn connect_and_apply(
    app: &mut App,
    online: &mut OnlineClient,
    ticket: &coup_tui::protocol::RoomTicket,
) {
    match online.connect(ticket).await {
        Ok(messages) => {
            for message in messages {
                apply_server(app, message);
            }
        }
        Err(error) => app.error = error,
    }
}

fn apply_server(app: &mut App, message: ServerMessage) {
    match message {
        ServerMessage::Welcome { room_code, .. } => {
            app.room_code = room_code;
            app.mode = Mode::Online;
        }
        ServerMessage::Snapshot { snapshot } => app.apply_snapshot(*snapshot),
        ServerMessage::Error { message, .. } => app.error = message,
    }
}
