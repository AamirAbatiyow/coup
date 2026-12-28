use ratatui::backend::TestBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

use crate::app::{exchange_pool, opponents, App, Prompt, Screen, TargetAction};
use crate::engine::Role;
use crate::protocol::{PublicCard, TableSnapshot};

const GOLD: Color = Color::Rgb(232, 196, 104);
const CRIMSON: Color = Color::Rgb(196, 64, 64);
const IVORY: Color = Color::Rgb(236, 228, 210);
const MUTED: Color = Color::Rgb(140, 132, 118);
const FELT: Color = Color::Rgb(18, 42, 36);
const INK: Color = Color::Rgb(12, 14, 16);

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(INK).fg(IVORY)),
        area,
    );
    match app.screen {
        Screen::Menu => draw_menu(frame, app, area),
        Screen::Name => draw_name(frame, app, area),
        Screen::JoinCode => draw_code(frame, app, area),
        Screen::Lobby => draw_lobby(frame, app, area),
        Screen::Table => draw_table(frame, app, area),
        Screen::Help => draw_help(frame, area),
    }
}

pub fn render_to_string(app: &App, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("test terminal");
    terminal.draw(|frame| draw(frame, app)).expect("draw");
    buffer_text(terminal.backend())
}

fn buffer_text(backend: &TestBackend) -> String {
    let buffer = backend.buffer();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        if y + 1 != buffer.area.height {
            out.push('\n');
        }
    }
    out
}

fn draw_menu(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GOLD))
        .title(Span::styled(
            " COUP ",
            Style::default().fg(GOLD).add_modifier(Modifier::BOLD),
        ));
    let text = vec![
        Line::from(""),
        Line::from(Span::styled(
            "A table for bluff, challenge, and last influence.",
            Style::default().fg(IVORY),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  l  Local vs bots",
            Style::default().fg(GOLD),
        )),
        Line::from(Span::styled(
            "  o  Online room  (browser friends welcome)",
            Style::default().fg(GOLD),
        )),
        Line::from(Span::styled("  ?  Help", Style::default().fg(MUTED))),
        Line::from(Span::styled("  q  Quit", Style::default().fg(MUTED))),
        Line::from(""),
        Line::from(Span::styled(
            format!("Playing as {}", app.name),
            Style::default().fg(MUTED),
        )),
    ];
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn draw_name(frame: &mut Frame, app: &App, area: Rect) {
    let title = match app.mode {
        crate::app::Mode::Local => " LOCAL TABLE ",
        crate::app::Mode::Online => " ONLINE TABLE ",
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GOLD))
        .title(title);
    let text = vec![
        Line::from(""),
        Line::from("Enter your name, then press Enter."),
        Line::from(""),
        Line::from(Span::styled(
            format!("> {}_", app.draft),
            Style::default().fg(GOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(&app.error, Style::default().fg(CRIMSON))),
    ];
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn draw_code(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GOLD))
        .title(" JOIN ROOM ");
    let text = vec![
        Line::from(""),
        Line::from("Type the 4-letter room code."),
        Line::from(""),
        Line::from(Span::styled(
            format!("> {}_", app.draft),
            Style::default().fg(GOLD),
        )),
        Line::from(Span::styled(&app.error, Style::default().fg(CRIMSON))),
    ];
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn draw_lobby(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(area);
    let header = if app.room_code.is_empty() {
        " ONLINE LOBBY ".to_string()
    } else {
        format!(" ROOM {} ", app.room_code)
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            header,
            Style::default().fg(GOLD).add_modifier(Modifier::BOLD),
        )))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(GOLD)),
        ),
        chunks[0],
    );
    let mut lines = Vec::new();
    if let Some(snapshot) = &app.snapshot {
        lines.push(Line::from(format!(
            "Share code {}  ·  {}",
            snapshot.room_code, snapshot.join_path
        )));
        lines.push(Line::from(""));
        for player in &snapshot.players {
            let tag = if player.bot {
                "bot"
            } else if player.host {
                "host"
            } else {
                "player"
            };
            lines.push(Line::from(format!("  {}  ({tag})", player.name)));
        }
    } else {
        lines.push(Line::from("c  create a room"));
        lines.push(Line::from("j  join with a code"));
    }
    if !app.error.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            app.error.clone(),
            Style::default().fg(CRIMSON),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(FELT))
                .title(" SEATS "),
        ),
        chunks[1],
    );
    frame.render_widget(
        Paragraph::new("a add bot   s start   ? help   q quit").style(Style::default().fg(MUTED)),
        chunks[2],
    );
}

fn draw_table(frame: &mut Frame, app: &App, area: Rect) {
    let Some(snapshot) = &app.snapshot else {
        return;
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(4),
            Constraint::Min(8),
            Constraint::Length(6),
            Constraint::Length(2),
        ])
        .split(area);
    draw_header(frame, snapshot, chunks[0]);
    draw_you(frame, snapshot, chunks[1]);
    let mid = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(chunks[2]);
    draw_seats(frame, snapshot, mid[0]);
    draw_log(frame, snapshot, mid[1]);
    draw_actions(frame, app, snapshot, chunks[3]);
    let footer = if app.error.is_empty() {
        snapshot.phase_label.clone()
    } else {
        app.error.clone()
    };
    frame.render_widget(
        Paragraph::new(footer).style(Style::default().fg(if app.error.is_empty() {
            GOLD
        } else {
            CRIMSON
        })),
        chunks[4],
    );
}

fn draw_header(frame: &mut Frame, snapshot: &TableSnapshot, area: Rect) {
    let title = format!(
        " COUP   ROOM {}   TURN {}   TREASURY {} ",
        snapshot.room_code, snapshot.turn, snapshot.treasury
    );
    frame.render_widget(
        Paragraph::new(title)
            .style(Style::default().fg(GOLD).add_modifier(Modifier::BOLD))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(GOLD)),
            ),
        area,
    );
}

fn draw_you(frame: &mut Frame, snapshot: &TableSnapshot, area: Rect) {
    let mut spans = vec![Span::styled(" YOU  ", Style::default().fg(GOLD))];
    if let Some(you) = &snapshot.you {
        if let Some(player) = snapshot.players.iter().find(|player| player.id == you.id) {
            spans.push(Span::raw(format!(
                "{}   {} coins   ",
                player.name, player.coins
            )));
        }
        for card in &you.cards {
            spans.push(card_span(card));
            spans.push(Span::raw(" "));
        }
        if you.cards.is_empty() {
            spans.push(Span::styled("no influence", Style::default().fg(MUTED)));
        }
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(FELT))
                .title(" HAND "),
        ),
        area,
    );
}

fn draw_seats(frame: &mut Frame, snapshot: &TableSnapshot, area: Rect) {
    let you = snapshot.you.as_ref().map(|you| you.id.as_str());
    let mut lines = Vec::new();
    for player in &snapshot.players {
        if Some(player.id.as_str()) == you {
            continue;
        }
        let marker = if snapshot.waiting_on.iter().any(|id| id == &player.id) {
            ">"
        } else {
            " "
        };
        let hidden = "[??] ".repeat(player.influence_count);
        let revealed = player
            .revealed
            .iter()
            .map(|card| card.role.name())
            .collect::<Vec<_>>()
            .join(" ");
        let state = if player.alive { "" } else { "  out" };
        lines.push(Line::from(format!(
            "{marker} {:<12} {:>2}c  {hidden}{revealed}{state}",
            player.name, player.coins
        )));
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(FELT))
                .title(" TABLE "),
        ),
        area,
    );
}

fn draw_log(frame: &mut Frame, snapshot: &TableSnapshot, area: Rect) {
    let height = area.height.saturating_sub(2) as usize;
    let start = snapshot.log.len().saturating_sub(height);
    let lines: Vec<Line> = snapshot.log[start..]
        .iter()
        .enumerate()
        .map(|(offset, line)| Line::from(format!("{:>2}  {line}", start + offset + 1)))
        .collect();
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: true }).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(FELT))
                .title(" LOG "),
        ),
        area,
    );
}

fn draw_actions(frame: &mut Frame, app: &App, snapshot: &TableSnapshot, area: Rect) {
    let text = action_lines(app, snapshot);
    frame.render_widget(
        Paragraph::new(text).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(GOLD))
                .title(" ACTIONS "),
        ),
        area,
    );
}

fn action_lines(app: &App, snapshot: &TableSnapshot) -> Vec<Line<'static>> {
    match &app.prompt {
        Prompt::Target { action } => {
            let verb = match action {
                TargetAction::Coup => "Coup",
                TargetAction::Assassinate => "Assassinate",
                TargetAction::Steal => "Steal from",
            };
            let mut lines = vec![Line::from(format!("{verb} which seat?"))];
            for (index, player) in opponents(snapshot).iter().enumerate() {
                lines.push(Line::from(format!("  {}  {}", index + 1, player.name)));
            }
            lines.push(Line::from("Esc cancel"));
            lines
        }
        Prompt::BlockRole => vec![
            Line::from("Block with:"),
            Line::from("  1  Captain"),
            Line::from("  2  Ambassador"),
        ],
        Prompt::Exchange { selected } => {
            let mut lines = vec![Line::from("Select 2 cards to return, then Enter.")];
            for (index, card) in exchange_pool(snapshot).iter().enumerate() {
                let mark = if selected.iter().any(|id| id == &card.id) {
                    "*"
                } else {
                    " "
                };
                lines.push(Line::from(format!(
                    " {mark}{}  {}",
                    index + 1,
                    card.role.name()
                )));
            }
            lines
        }
        Prompt::Idle => idle_actions(snapshot),
    }
}

fn idle_actions(snapshot: &TableSnapshot) -> Vec<Line<'static>> {
    if snapshot.phase_kind == "gameOver" {
        let winner = snapshot
            .winner_id
            .as_ref()
            .and_then(|id| snapshot.players.iter().find(|player| player.id == *id))
            .map(|player| player.name.clone())
            .unwrap_or_else(|| "Someone".into());
        return vec![
            Line::from(format!("{winner} wins.")),
            Line::from("r rematch    q quit"),
        ];
    }
    if snapshot.legal.is_empty() {
        return vec![Line::from("Waiting on the table.")];
    }
    let mut lines = Vec::new();
    if snapshot.phase_kind == "awaitAction" {
        lines.push(Line::from(
            "1 Income  2 Foreign Aid  3 Coup  4 Tax  5 Assassinate  6 Steal  7 Exchange",
        ));
    }
    if snapshot
        .legal
        .iter()
        .any(|command| matches!(command, crate::engine::Command::Challenge))
    {
        lines.push(Line::from("c Challenge    p Pass"));
    } else if snapshot
        .legal
        .iter()
        .any(|command| matches!(command, crate::engine::Command::Pass))
    {
        lines.push(Line::from("b Block    p Pass"));
    }
    if snapshot
        .legal
        .iter()
        .any(|command| matches!(command, crate::engine::Command::Prove { .. }))
    {
        lines.push(Line::from("1-2 prove with that card    n concede"));
    } else if snapshot
        .legal
        .iter()
        .any(|command| matches!(command, crate::engine::Command::Concede))
    {
        lines.push(Line::from("n concede"));
    }
    if snapshot
        .legal
        .iter()
        .any(|command| matches!(command, crate::engine::Command::Reveal { .. }))
    {
        lines.push(Line::from("1-2 reveal that influence"));
    }
    if snapshot.phase_kind == "awaitExchange" {
        lines.push(Line::from("1-4 toggle cards, Enter returns two"));
    }
    lines.push(Line::from("? help    q quit"));
    lines
}

fn card_span(card: &PublicCard) -> Span<'static> {
    Span::styled(
        format!("[{}]", card.role.name()),
        Style::default()
            .fg(role_color(card.role))
            .add_modifier(Modifier::BOLD),
    )
}

fn role_color(role: Role) -> Color {
    match role {
        Role::Duke => GOLD,
        Role::Assassin => CRIMSON,
        Role::Captain => Color::Rgb(88, 148, 196),
        Role::Ambassador => Color::Rgb(96, 168, 112),
        Role::Contessa => Color::Rgb(176, 112, 196),
    }
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from("1-7 actions on your turn. Targeted actions ask for a seat number."),
        Line::from("c challenge, b block, p pass during a response window."),
        Line::from("n concede a challenge. 1-2 prove or reveal a card."),
        Line::from("Exchange: toggle cards with 1-4, Enter returns two."),
        Line::from("Online: c create, j join, a add bot, s start, r rematch."),
        Line::from("Hidden cards stay [??]. Only your hand is named."),
        Line::from(""),
        Line::from("Press any key to return."),
    ];
    frame.render_widget(
        Paragraph::new(text).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(GOLD))
                .title(" HELP "),
        ),
        area,
    );
}
