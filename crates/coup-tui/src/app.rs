use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::engine::{Command, Role};
use crate::protocol::{SeatRole, TableSnapshot};
use crate::session::{command_id, LocalTable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Name,
    JoinCode,
    Lobby,
    Table,
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Local,
    Online,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    Idle,
    Target { action: TargetAction },
    BlockRole,
    Exchange { selected: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetAction {
    Coup,
    Assassinate,
    Steal,
}

#[derive(Clone, Debug)]
pub enum Intent {
    None,
    Quit,
    StartOffline,
    CreateOnline,
    JoinOnline,
    HostStart,
    HostAddBot,
    HostRematch,
    Command(Command),
}

pub struct App {
    pub screen: Screen,
    pub mode: Mode,
    pub name: String,
    pub room_code: String,
    pub draft: String,
    pub status: String,
    pub error: String,
    pub snapshot: Option<TableSnapshot>,
    pub prompt: Prompt,
    pub help_from: Screen,
    pub local: Option<LocalTable>,
    pub pending_command_id: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::Menu,
            mode: Mode::Local,
            name: "Player".into(),
            room_code: String::new(),
            draft: String::new(),
            status: "Coup".into(),
            error: String::new(),
            snapshot: None,
            prompt: Prompt::Idle,
            help_from: Screen::Menu,
            local: None,
            pending_command_id: None,
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: TableSnapshot) {
        self.room_code = snapshot.room_code.clone();
        self.snapshot = Some(snapshot);
        self.prompt = Prompt::Idle;
        if self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.started)
            .unwrap_or(false)
        {
            self.screen = Screen::Table;
        } else {
            self.screen = Screen::Lobby;
        }
    }

    pub fn start_offline(&mut self, bots: usize, seed: u64) -> Result<(), String> {
        let table = LocalTable::offline(&self.name, bots, seed)?;
        self.mode = Mode::Local;
        self.local = Some(table);
        self.refresh_local();
        Ok(())
    }

    pub fn refresh_local(&mut self) {
        if let Some(table) = &self.local {
            self.apply_snapshot(table.snapshot());
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Intent {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Intent::Quit;
        }
        match self.screen {
            Screen::Menu => self.menu_key(key),
            Screen::Name => self.name_key(key),
            Screen::JoinCode => self.code_key(key),
            Screen::Lobby => self.lobby_key(key),
            Screen::Table => self.table_key(key),
            Screen::Help => {
                self.screen = self.help_from.clone();
                Intent::None
            }
        }
    }

    fn menu_key(&mut self, key: KeyEvent) -> Intent {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => Intent::Quit,
            KeyCode::Char('?') => {
                self.help_from = Screen::Menu;
                self.screen = Screen::Help;
                Intent::None
            }
            KeyCode::Char('l') | KeyCode::Char('1') => {
                self.mode = Mode::Local;
                self.draft = self.name.clone();
                self.screen = Screen::Name;
                Intent::None
            }
            KeyCode::Char('o') | KeyCode::Char('2') => {
                self.mode = Mode::Online;
                self.draft = self.name.clone();
                self.screen = Screen::Name;
                Intent::None
            }
            _ => Intent::None,
        }
    }

    fn name_key(&mut self, key: KeyEvent) -> Intent {
        match key.code {
            KeyCode::Esc => {
                self.screen = Screen::Menu;
                Intent::None
            }
            KeyCode::Enter => {
                let name = self.draft.trim().to_string();
                if !crate::protocol::valid_name(&name) {
                    self.error = "Name must be 1-24 letters, digits, space, _ or -.".into();
                    return Intent::None;
                }
                self.name = name;
                self.error.clear();
                match self.mode {
                    Mode::Local => Intent::StartOffline,
                    Mode::Online => {
                        self.draft.clear();
                        self.screen = Screen::Lobby;
                        self.status = "Create a room or join with a 4-letter code.".into();
                        Intent::None
                    }
                }
            }
            KeyCode::Backspace => {
                self.draft.pop();
                Intent::None
            }
            KeyCode::Char(ch) if self.draft.len() < 24 => {
                self.draft.push(ch);
                Intent::None
            }
            _ => Intent::None,
        }
    }

    fn code_key(&mut self, key: KeyEvent) -> Intent {
        match key.code {
            KeyCode::Esc => {
                self.screen = Screen::Lobby;
                Intent::None
            }
            KeyCode::Enter => {
                let code = crate::protocol::normalize_room_code(&self.draft);
                if !crate::protocol::valid_room_code(&code) {
                    self.error = "Room codes are 4 letters.".into();
                    return Intent::None;
                }
                self.room_code = code;
                self.error.clear();
                Intent::JoinOnline
            }
            KeyCode::Backspace => {
                self.draft.pop();
                Intent::None
            }
            KeyCode::Char(ch) if self.draft.len() < 4 && ch.is_ascii_alphabetic() => {
                self.draft.push(ch.to_ascii_uppercase());
                Intent::None
            }
            _ => Intent::None,
        }
    }

    fn lobby_key(&mut self, key: KeyEvent) -> Intent {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => Intent::Quit,
            KeyCode::Char('?') => {
                self.help_from = Screen::Lobby;
                self.screen = Screen::Help;
                Intent::None
            }
            KeyCode::Char('c') if self.mode == Mode::Online && self.snapshot.is_none() => {
                Intent::CreateOnline
            }
            KeyCode::Char('j') if self.mode == Mode::Online && self.snapshot.is_none() => {
                self.draft.clear();
                self.screen = Screen::JoinCode;
                Intent::None
            }
            KeyCode::Char('a') => Intent::HostAddBot,
            KeyCode::Char('s') | KeyCode::Enter => Intent::HostStart,
            _ => Intent::None,
        }
    }

    fn table_key(&mut self, key: KeyEvent) -> Intent {
        match key.code {
            KeyCode::Char('q') => Intent::Quit,
            KeyCode::Char('?') => {
                self.help_from = Screen::Table;
                self.screen = Screen::Help;
                Intent::None
            }
            KeyCode::Esc => {
                self.prompt = Prompt::Idle;
                Intent::None
            }
            _ => self.play_key(key),
        }
    }

    fn play_key(&mut self, key: KeyEvent) -> Intent {
        let Some(snapshot) = self.snapshot.clone() else {
            return Intent::None;
        };
        if snapshot.phase_kind == "gameOver" {
            if matches!(key.code, KeyCode::Char('r') | KeyCode::Enter) {
                return Intent::HostRematch;
            }
            return Intent::None;
        }
        match &self.prompt {
            Prompt::Target { action } => self.target_key(key, action.clone(), &snapshot),
            Prompt::BlockRole => self.block_role_key(key, &snapshot),
            Prompt::Exchange { selected } => self.exchange_key(key, selected.clone(), &snapshot),
            Prompt::Idle => self.idle_play_key(key, &snapshot),
        }
    }

    fn idle_play_key(&mut self, key: KeyEvent, snapshot: &TableSnapshot) -> Intent {
        let legal = &snapshot.legal;
        match key.code {
            KeyCode::Char('1') if has_kind(legal, "income") => self.emit(Command::Income),
            KeyCode::Char('2') if has_kind(legal, "foreignAid") => self.emit(Command::ForeignAid),
            KeyCode::Char('3')
                if legal
                    .iter()
                    .any(|command| matches!(command, Command::Coup { .. })) =>
            {
                self.prompt = Prompt::Target {
                    action: TargetAction::Coup,
                };
                Intent::None
            }
            KeyCode::Char('4') if has_kind(legal, "tax") => self.emit(Command::Tax),
            KeyCode::Char('5')
                if legal
                    .iter()
                    .any(|command| matches!(command, Command::Assassinate { .. })) =>
            {
                self.prompt = Prompt::Target {
                    action: TargetAction::Assassinate,
                };
                Intent::None
            }
            KeyCode::Char('6')
                if legal
                    .iter()
                    .any(|command| matches!(command, Command::Steal { .. })) =>
            {
                self.prompt = Prompt::Target {
                    action: TargetAction::Steal,
                };
                Intent::None
            }
            KeyCode::Char('7') if has_kind(legal, "exchange") => self.emit(Command::Exchange),
            KeyCode::Char('c') if has_kind(legal, "challenge") => self.emit(Command::Challenge),
            KeyCode::Char('p') if has_kind(legal, "pass") => self.emit(Command::Pass),
            KeyCode::Char('b')
                if legal
                    .iter()
                    .any(|command| matches!(command, Command::Block { .. })) =>
            {
                let roles: Vec<Role> = legal
                    .iter()
                    .filter_map(|command| match command {
                        Command::Block { role } => Some(*role),
                        _ => None,
                    })
                    .collect();
                if roles.len() == 1 {
                    self.emit(Command::Block { role: roles[0] })
                } else {
                    self.prompt = Prompt::BlockRole;
                    Intent::None
                }
            }
            KeyCode::Char('n') if has_kind(legal, "concede") => self.emit(Command::Concede),
            KeyCode::Char(ch @ '1'..='4')
                if legal.iter().any(|command| {
                    matches!(command, Command::Prove { .. } | Command::Reveal { .. })
                }) =>
            {
                let index = (ch as u8 - b'1') as usize;
                if let Some(command) = legal.iter().find(|command| match command {
                    Command::Prove { influence_index } | Command::Reveal { influence_index } => {
                        *influence_index == index
                    }
                    _ => false,
                }) {
                    self.emit(command.clone())
                } else {
                    Intent::None
                }
            }
            _ if snapshot.phase_kind == "awaitExchange"
                && snapshot
                    .you
                    .as_ref()
                    .map(|you| you.role == SeatRole::Player)
                    .unwrap_or(false)
                && !legal.is_empty() =>
            {
                self.prompt = Prompt::Exchange {
                    selected: Vec::new(),
                };
                self.exchange_key(key, Vec::new(), snapshot)
            }
            _ => Intent::None,
        }
    }

    fn target_key(
        &mut self,
        key: KeyEvent,
        action: TargetAction,
        snapshot: &TableSnapshot,
    ) -> Intent {
        let KeyCode::Char(ch @ '1'..='6') = key.code else {
            return Intent::None;
        };
        let index = (ch as u8 - b'1') as usize;
        let opponents = opponents(snapshot);
        let Some(target) = opponents.get(index) else {
            return Intent::None;
        };
        let command = match action {
            TargetAction::Coup => Command::Coup {
                target: target.id.clone(),
            },
            TargetAction::Assassinate => Command::Assassinate {
                target: target.id.clone(),
            },
            TargetAction::Steal => Command::Steal {
                target: target.id.clone(),
            },
        };
        if snapshot.legal.iter().any(|legal| legal == &command) {
            self.prompt = Prompt::Idle;
            self.emit(command)
        } else {
            Intent::None
        }
    }

    fn block_role_key(&mut self, key: KeyEvent, snapshot: &TableSnapshot) -> Intent {
        let role = match key.code {
            KeyCode::Char('1') => Role::Captain,
            KeyCode::Char('2') => Role::Ambassador,
            _ => return Intent::None,
        };
        let command = Command::Block { role };
        if snapshot.legal.iter().any(|legal| legal == &command) {
            self.prompt = Prompt::Idle;
            self.emit(command)
        } else {
            Intent::None
        }
    }

    fn exchange_key(
        &mut self,
        key: KeyEvent,
        mut selected: Vec<String>,
        snapshot: &TableSnapshot,
    ) -> Intent {
        let pool = exchange_pool(snapshot);
        match key.code {
            KeyCode::Char(ch @ '1'..='4') => {
                let index = (ch as u8 - b'1') as usize;
                if let Some(card) = pool.get(index) {
                    if let Some(position) = selected.iter().position(|id| id == &card.id) {
                        selected.remove(position);
                    } else if selected.len() < 2 {
                        selected.push(card.id.clone());
                    }
                }
                self.prompt = Prompt::Exchange { selected };
                Intent::None
            }
            KeyCode::Enter if selected.len() == 2 => {
                let command = Command::ReturnCards {
                    card_ids: [selected[0].clone(), selected[1].clone()],
                };
                let flipped = Command::ReturnCards {
                    card_ids: [selected[1].clone(), selected[0].clone()],
                };
                if snapshot
                    .legal
                    .iter()
                    .any(|legal| legal == &command || legal == &flipped)
                {
                    self.prompt = Prompt::Idle;
                    self.emit(command)
                } else {
                    Intent::None
                }
            }
            _ => Intent::None,
        }
    }

    fn emit(&mut self, command: Command) -> Intent {
        self.error.clear();
        self.pending_command_id = Some(command_id());
        if let Some(table) = self.local.as_mut() {
            if let Err(error) = table.apply_human(command.clone()) {
                self.error = error;
                return Intent::None;
            }
            self.refresh_local();
            return Intent::None;
        }
        Intent::Command(command)
    }
}

fn has_kind(legal: &[Command], kind: &str) -> bool {
    legal.iter().any(|command| {
        matches!(
            (kind, command),
            ("income", Command::Income)
                | ("foreignAid", Command::ForeignAid)
                | ("tax", Command::Tax)
                | ("exchange", Command::Exchange)
                | ("challenge", Command::Challenge)
                | ("pass", Command::Pass)
                | ("concede", Command::Concede)
        )
    })
}

pub fn opponents(snapshot: &TableSnapshot) -> Vec<crate::protocol::SnapshotPlayer> {
    let you = snapshot.you.as_ref().map(|you| you.id.as_str());
    snapshot
        .players
        .iter()
        .filter(|player| player.alive && Some(player.id.as_str()) != you)
        .cloned()
        .collect()
}

pub fn exchange_pool(snapshot: &TableSnapshot) -> Vec<crate::protocol::PublicCard> {
    let mut pool = snapshot
        .you
        .as_ref()
        .map(|you| you.cards.clone())
        .unwrap_or_default();
    if let Some(drawn) = snapshot
        .you
        .as_ref()
        .and_then(|you| you.exchange_drawn.clone())
    {
        pool.extend(drawn);
    }
    pool
}

pub fn render_to_string(app: &App, width: u16, height: u16) -> String {
    crate::ui::render_to_string(app, width, height)
}
