use crate::engine::{check_invariants, legal_moves, Game};
use crate::types::*;
use crate::view::{god_view, spectator_view, GodView, SpectatorView};
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 4] = b"CPLR";
const VERSION: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub version: u8,
    pub seed: u64,
    pub players: Vec<String>,
    pub moves: Vec<RecordedMove>,
}

impl Replay {
    pub fn new(seed: u64, players: Vec<String>) -> Self {
        Self {
            version: VERSION,
            seed,
            players,
            moves: Vec::new(),
        }
    }

    pub fn record(&mut self, mv: RecordedMove) {
        self.moves.push(mv);
    }

    pub fn to_compact_json(&self) -> Result<String, Error> {
        serde_json::to_string(&CompactReplay::from(self)).map_err(|_| Error::BadReplay)
    }

    pub fn from_compact_json(text: &str) -> Result<Self, Error> {
        let compact: CompactReplay = serde_json::from_str(text).map_err(|_| Error::BadReplay)?;
        compact.into_replay()
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.push(VERSION);
        out.extend_from_slice(&self.seed.to_le_bytes());
        if self.players.len() > 255 || self.players.len() < MIN_PLAYERS {
            return Err(Error::BadReplay);
        }
        out.push(self.players.len() as u8);
        for name in &self.players {
            let bytes = name.as_bytes();
            if bytes.len() > 255 {
                return Err(Error::BadReplay);
            }
            out.push(bytes.len() as u8);
            out.extend_from_slice(bytes);
        }
        out.extend_from_slice(&(self.moves.len() as u32).to_le_bytes());
        for mv in &self.moves {
            encode_move(&mut out, mv)?;
        }
        Ok(out)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut cur = Cursor { bytes, i: 0 };
        if cur.take(4)? != MAGIC {
            return Err(Error::BadReplay);
        }
        let version = cur.u8()?;
        if version != VERSION {
            return Err(Error::BadReplay);
        }
        let seed = cur.u64()?;
        let n = cur.u8()? as usize;
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&n) {
            return Err(Error::BadReplay);
        }
        let mut players = Vec::with_capacity(n);
        for _ in 0..n {
            let len = cur.u8()? as usize;
            let raw = cur.take(len)?;
            players.push(String::from_utf8(raw.to_vec()).map_err(|_| Error::BadReplay)?);
        }
        let m = cur.u32()? as usize;
        let mut moves = Vec::with_capacity(m);
        for _ in 0..m {
            moves.push(decode_move(&mut cur)?);
        }
        if cur.i != bytes.len() {
            return Err(Error::BadReplay);
        }
        Ok(Self {
            version,
            seed,
            players,
            moves,
        })
    }

    pub fn play(&self) -> Result<Game, Error> {
        let mut game = Game::new(self.seed, &self.players)?;
        for mv in &self.moves {
            game.apply(mv.player, mv.command)?;
            check_invariants(&game)?;
        }
        Ok(game)
    }
}

#[derive(Serialize, Deserialize)]
struct CompactReplay {
    v: u8,
    s: u64,
    p: Vec<String>,
    a: Vec<CompactMove>,
}

#[derive(Serialize, Deserialize)]
struct CompactMove {
    u: u8,
    c: CompactCommand,
}

#[derive(Serialize, Deserialize)]
struct CompactCommand {
    k: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    t: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    r: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    i: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    j: Option<u8>,
}

impl From<&Replay> for CompactReplay {
    fn from(replay: &Replay) -> Self {
        Self {
            v: replay.version,
            s: replay.seed,
            p: replay.players.clone(),
            a: replay
                .moves
                .iter()
                .map(|mv| CompactMove {
                    u: mv.player.0,
                    c: CompactCommand::from_command(&mv.command),
                })
                .collect(),
        }
    }
}

impl CompactReplay {
    fn into_replay(self) -> Result<Replay, Error> {
        if self.v != VERSION {
            return Err(Error::BadReplay);
        }
        let mut moves = Vec::with_capacity(self.a.len());
        for mv in self.a {
            moves.push(RecordedMove {
                player: PlayerId(mv.u),
                command: mv.c.into_command()?,
            });
        }
        Ok(Replay {
            version: self.v,
            seed: self.s,
            players: self.p,
            moves,
        })
    }
}

impl CompactCommand {
    fn from_command(command: &Command) -> Self {
        let mut out = CompactCommand {
            k: String::new(),
            t: None,
            r: None,
            i: None,
            j: None,
        };
        match command {
            Command::Income => out.k = "I".into(),
            Command::ForeignAid => out.k = "FA".into(),
            Command::Tax => out.k = "T".into(),
            Command::Exchange => out.k = "E".into(),
            Command::Challenge => out.k = "Ch".into(),
            Command::Pass => out.k = "P".into(),
            Command::Concede => out.k = "Co".into(),
            Command::Coup { target } => {
                out.k = "C".into();
                out.t = Some(target.0);
            }
            Command::Assassinate { target } => {
                out.k = "A".into();
                out.t = Some(target.0);
            }
            Command::Steal { target } => {
                out.k = "S".into();
                out.t = Some(target.0);
            }
            Command::Block { role } => {
                out.k = "B".into();
                out.r = Some(role.index() as u8);
            }
            Command::Prove { influence_index } => {
                out.k = "Pr".into();
                out.i = Some(*influence_index);
            }
            Command::Reveal { influence_index } => {
                out.k = "R".into();
                out.i = Some(*influence_index);
            }
            Command::ReturnCards { i, j } => {
                out.k = "Ret".into();
                out.i = Some(*i);
                out.j = Some(*j);
            }
        }
        out
    }

    fn into_command(self) -> Result<Command, Error> {
        match self.k.as_str() {
            "I" => Ok(Command::Income),
            "FA" => Ok(Command::ForeignAid),
            "T" => Ok(Command::Tax),
            "E" => Ok(Command::Exchange),
            "Ch" => Ok(Command::Challenge),
            "P" => Ok(Command::Pass),
            "Co" => Ok(Command::Concede),
            "C" => Ok(Command::Coup {
                target: PlayerId(self.t.ok_or(Error::BadReplay)?),
            }),
            "A" => Ok(Command::Assassinate {
                target: PlayerId(self.t.ok_or(Error::BadReplay)?),
            }),
            "S" => Ok(Command::Steal {
                target: PlayerId(self.t.ok_or(Error::BadReplay)?),
            }),
            "B" => Ok(Command::Block {
                role: Role::from_index(self.r.ok_or(Error::BadReplay)?).ok_or(Error::BadReplay)?,
            }),
            "Pr" => Ok(Command::Prove {
                influence_index: self.i.ok_or(Error::BadReplay)?,
            }),
            "R" => Ok(Command::Reveal {
                influence_index: self.i.ok_or(Error::BadReplay)?,
            }),
            "Ret" => Ok(Command::ReturnCards {
                i: self.i.ok_or(Error::BadReplay)?,
                j: self.j.ok_or(Error::BadReplay)?,
            }),
            _ => Err(Error::BadReplay),
        }
    }
}

fn encode_move(out: &mut Vec<u8>, mv: &RecordedMove) -> Result<(), Error> {
    out.push(mv.player.0);
    match mv.command {
        Command::Income => out.push(0),
        Command::ForeignAid => out.push(1),
        Command::Coup { target } => {
            out.push(2);
            out.push(target.0);
        }
        Command::Tax => out.push(3),
        Command::Assassinate { target } => {
            out.push(4);
            out.push(target.0);
        }
        Command::Steal { target } => {
            out.push(5);
            out.push(target.0);
        }
        Command::Exchange => out.push(6),
        Command::Challenge => out.push(7),
        Command::Pass => out.push(8),
        Command::Block { role } => {
            out.push(9);
            out.push(role.index() as u8);
        }
        Command::Prove { influence_index } => {
            out.push(10);
            out.push(influence_index);
        }
        Command::Concede => out.push(11),
        Command::Reveal { influence_index } => {
            out.push(12);
            out.push(influence_index);
        }
        Command::ReturnCards { i, j } => {
            out.push(13);
            out.push(i);
            out.push(j);
        }
    }
    Ok(())
}

fn decode_move(cur: &mut Cursor<'_>) -> Result<RecordedMove, Error> {
    let player = PlayerId(cur.u8()?);
    let command = match cur.u8()? {
        0 => Command::Income,
        1 => Command::ForeignAid,
        2 => Command::Coup {
            target: PlayerId(cur.u8()?),
        },
        3 => Command::Tax,
        4 => Command::Assassinate {
            target: PlayerId(cur.u8()?),
        },
        5 => Command::Steal {
            target: PlayerId(cur.u8()?),
        },
        6 => Command::Exchange,
        7 => Command::Challenge,
        8 => Command::Pass,
        9 => Command::Block {
            role: Role::from_index(cur.u8()?).ok_or(Error::BadReplay)?,
        },
        10 => Command::Prove {
            influence_index: cur.u8()?,
        },
        11 => Command::Concede,
        12 => Command::Reveal {
            influence_index: cur.u8()?,
        },
        13 => Command::ReturnCards {
            i: cur.u8()?,
            j: cur.u8()?,
        },
        _ => return Err(Error::BadReplay),
    };
    Ok(RecordedMove { player, command })
}

struct Cursor<'a> {
    bytes: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        if self.i + n > self.bytes.len() {
            return Err(Error::Truncated);
        }
        let slice = &self.bytes[self.i..self.i + n];
        self.i += n;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, Error> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

#[derive(Clone, Debug)]
pub struct Scrubber {
    replay: Replay,
    states: Vec<Game>,
    cursor: usize,
}

impl Scrubber {
    pub fn from_replay(replay: Replay) -> Result<Self, Error> {
        let mut game = Game::new(replay.seed, &replay.players)?;
        check_invariants(&game)?;
        let mut states = vec![game.clone()];
        for mv in &replay.moves {
            let legal = legal_moves(&game);
            if !legal
                .iter()
                .any(|m| m.player == mv.player && m.command == mv.command)
            {
                return Err(Error::IllegalMove);
            }
            game.apply(mv.player, mv.command)?;
            check_invariants(&game)?;
            states.push(game.clone());
        }
        Ok(Self {
            replay,
            states,
            cursor: 0,
        })
    }

    pub fn replay(&self) -> &Replay {
        &self.replay
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn len(&self) -> usize {
        self.replay.moves.len()
    }

    pub fn is_empty(&self) -> bool {
        self.replay.moves.is_empty()
    }

    pub fn current(&self) -> &Game {
        &self.states[self.cursor]
    }

    pub fn at_start(&self) -> bool {
        self.cursor == 0
    }

    pub fn at_end(&self) -> bool {
        self.cursor == self.replay.moves.len()
    }

    pub fn step_forward(&mut self) -> Result<&Game, Error> {
        if self.at_end() {
            return Err(Error::GameOver);
        }
        self.cursor += 1;
        Ok(self.current())
    }

    pub fn step_back(&mut self) -> Result<&Game, Error> {
        if self.at_start() {
            return Err(Error::WrongPhase);
        }
        self.cursor -= 1;
        Ok(self.current())
    }

    pub fn seek(&mut self, index: usize) -> Result<&Game, Error> {
        if index > self.replay.moves.len() {
            return Err(Error::BadReplay);
        }
        self.cursor = index;
        Ok(self.current())
    }

    pub fn rewind(&mut self) -> &Game {
        self.cursor = 0;
        self.current()
    }

    pub fn finish(&mut self) -> &Game {
        self.cursor = self.replay.moves.len();
        self.current()
    }

    pub fn spectator_view(&self) -> SpectatorView {
        spectator_view(self.current())
    }

    pub fn god_view(&self) -> GodView {
        god_view(self.current())
    }

    pub fn states(&self) -> &[Game] {
        &self.states
    }
}
