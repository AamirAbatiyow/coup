use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossbeam_queue::SegQueue;
use dashmap::mapref::entry::Entry;
use dashmap::DashMap;
use rand::Rng;

use crate::clock::{Clock, SystemClock};
use crate::types::{
    validate_max_players, LobbyEntry, MatchmakerConfig, MatchmakerError, MatchmakerStats, PlayerId,
    QuickMatchOutcome, RoomCode, RoomPhase, RoomView, Visibility,
};

const CODE_ATTEMPTS: usize = 64;
const ROOM_SHARDS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ticket {
    Waiting,
    Matched(RoomCode),
    Cancelled,
}

struct Room {
    code: RoomCode,
    visibility: Visibility,
    phase: RoomPhase,
    host: PlayerId,
    max_players: u8,
    players: Vec<PlayerId>,
    created_at_ms: u64,
    last_activity_ms: u64,
}

impl Room {
    fn view(&self) -> RoomView {
        let seated = self.players.len() as u8;
        RoomView {
            code: self.code,
            visibility: self.visibility,
            phase: self.phase,
            host: self.host,
            players: self.players.clone(),
            max_players: self.max_players,
            open_seats: self.max_players.saturating_sub(seated),
            created_at_ms: self.created_at_ms,
            last_activity_ms: self.last_activity_ms,
        }
    }

    fn is_open_public_lobby(&self) -> bool {
        self.visibility == Visibility::Public
            && self.phase == RoomPhase::Lobby
            && (self.players.len() as u8) < self.max_players
    }

    fn should_evict(&self, now_ms: u64, idle_ttl_ms: u64, abandoned_ttl_ms: u64) -> bool {
        if self.phase == RoomPhase::Closed || self.players.is_empty() {
            return true;
        }
        let idle_for = now_ms.saturating_sub(self.last_activity_ms);
        match self.phase {
            RoomPhase::Lobby => idle_for >= idle_ttl_ms,
            RoomPhase::InProgress => idle_for >= abandoned_ttl_ms,
            RoomPhase::Closed => true,
        }
    }
}

const PHASE_LOBBY: u8 = 0;
const PHASE_IN_PROGRESS: u8 = 1;
const PHASE_CLOSED: u8 = 2;

fn phase_code(phase: RoomPhase) -> u8 {
    match phase {
        RoomPhase::Lobby => PHASE_LOBBY,
        RoomPhase::InProgress => PHASE_IN_PROGRESS,
        RoomPhase::Closed => PHASE_CLOSED,
    }
}

struct RoomSlot {
    last_activity_ms: AtomicU64,
    phase: AtomicU8,
    player_count: AtomicU8,
    state: Mutex<Room>,
}

impl RoomSlot {
    fn new(room: Room) -> Self {
        Self {
            last_activity_ms: AtomicU64::new(room.last_activity_ms),
            phase: AtomicU8::new(phase_code(room.phase)),
            player_count: AtomicU8::new(room.players.len() as u8),
            state: Mutex::new(room),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Room> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn publish(&self, room: &Room) {
        self.last_activity_ms
            .store(room.last_activity_ms, Ordering::Relaxed);
        self.phase.store(phase_code(room.phase), Ordering::Relaxed);
        self.player_count
            .store(room.players.len() as u8, Ordering::Relaxed);
    }
}

struct Counters {
    creates: AtomicU64,
    joins: AtomicU64,
    lookups: AtomicU64,
    leaves: AtomicU64,
    evictions: AtomicU64,
    matches_formed: AtomicU64,
}

impl Counters {
    fn new() -> Self {
        Self {
            creates: AtomicU64::new(0),
            joins: AtomicU64::new(0),
            lookups: AtomicU64::new(0),
            leaves: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
            matches_formed: AtomicU64::new(0),
        }
    }
}

struct RoomShard {
    rooms: HashMap<RoomCode, Arc<RoomSlot>>,
    lobby_idle: BTreeSet<(u64, RoomCode)>,
    game_idle: BTreeSet<(u64, RoomCode)>,
}

impl RoomShard {
    fn new() -> Self {
        Self {
            rooms: HashMap::new(),
            lobby_idle: BTreeSet::new(),
            game_idle: BTreeSet::new(),
        }
    }

    fn index_insert(&mut self, code: RoomCode, phase: RoomPhase, activity_ms: u64) {
        match phase {
            RoomPhase::Lobby => {
                self.lobby_idle.insert((activity_ms, code));
            }
            RoomPhase::InProgress => {
                self.game_idle.insert((activity_ms, code));
            }
            RoomPhase::Closed => {}
        }
    }

    fn index_remove(&mut self, code: RoomCode, phase: RoomPhase, activity_ms: u64) {
        match phase {
            RoomPhase::Lobby => {
                self.lobby_idle.remove(&(activity_ms, code));
            }
            RoomPhase::InProgress => {
                self.game_idle.remove(&(activity_ms, code));
            }
            RoomPhase::Closed => {}
        }
    }
}

struct ShardedRooms {
    shards: Vec<RwLock<RoomShard>>,
}

impl ShardedRooms {
    fn new() -> Self {
        let mut shards = Vec::with_capacity(ROOM_SHARDS);
        for _ in 0..ROOM_SHARDS {
            shards.push(RwLock::new(RoomShard::new()));
        }
        Self { shards }
    }

    fn shard(&self, code: RoomCode) -> &RwLock<RoomShard> {
        &self.shards[code.shard_index(ROOM_SHARDS)]
    }

    fn read(&self, code: RoomCode) -> std::sync::RwLockReadGuard<'_, RoomShard> {
        self.shard(code)
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self, code: RoomCode) -> std::sync::RwLockWriteGuard<'_, RoomShard> {
        self.shard(code)
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn get(&self, code: RoomCode) -> Option<Arc<RoomSlot>> {
        self.read(code).rooms.get(&code).cloned()
    }

    fn contains(&self, code: RoomCode) -> bool {
        self.read(code).rooms.contains_key(&code)
    }

    fn insert_new(&self, slot: Arc<RoomSlot>, view: &RoomView) -> bool {
        let mut shard = self.write(view.code);
        if shard.rooms.contains_key(&view.code) {
            return false;
        }
        shard.rooms.insert(view.code, slot);
        shard.index_insert(view.code, view.phase, view.last_activity_ms);
        true
    }

    fn remove(&self, code: RoomCode) {
        let mut shard = self.write(code);
        if let Some(slot) = shard.rooms.remove(&code) {
            let phase = match slot.phase.load(Ordering::Relaxed) {
                PHASE_IN_PROGRESS => RoomPhase::InProgress,
                PHASE_CLOSED => RoomPhase::Closed,
                _ => RoomPhase::Lobby,
            };
            let activity = slot.last_activity_ms.load(Ordering::Relaxed);
            shard.index_remove(code, phase, activity);
            shard.lobby_idle.remove(&(activity, code));
            shard.game_idle.remove(&(activity, code));
        }
    }

    fn reindex(
        &self,
        code: RoomCode,
        old_phase: RoomPhase,
        old_activity_ms: u64,
        new_phase: RoomPhase,
        new_activity_ms: u64,
    ) {
        let mut shard = self.write(code);
        if !shard.rooms.contains_key(&code) {
            return;
        }
        shard.index_remove(code, old_phase, old_activity_ms);
        shard.index_insert(code, new_phase, new_activity_ms);
    }

    fn len(&self) -> usize {
        self.shards
            .iter()
            .map(|shard| {
                shard
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .rooms
                    .len()
            })
            .sum()
    }

    fn expired_candidates(
        &self,
        now_ms: u64,
        idle_ttl_ms: u64,
        abandoned_ttl_ms: u64,
    ) -> Vec<RoomCode> {
        let mut out = Vec::new();
        for shard_lock in &self.shards {
            let shard = shard_lock
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if now_ms >= idle_ttl_ms {
                let lobby_cutoff = now_ms - idle_ttl_ms;
                for (_, code) in shard
                    .lobby_idle
                    .iter()
                    .take_while(|(ts, _)| *ts <= lobby_cutoff)
                {
                    out.push(*code);
                }
            }
            if now_ms >= abandoned_ttl_ms {
                let game_cutoff = now_ms - abandoned_ttl_ms;
                for (_, code) in shard
                    .game_idle
                    .iter()
                    .take_while(|(ts, _)| *ts <= game_cutoff)
                {
                    out.push(*code);
                }
            }
        }
        out
    }
}

struct Inner {
    rooms: ShardedRooms,
    player_rooms: DashMap<PlayerId, RoomCode>,
    open_public: DashMap<RoomCode, ()>,
    tickets: DashMap<PlayerId, Ticket>,
    waiting: SegQueue<PlayerId>,
    waiting_len: AtomicUsize,
    clock: Arc<dyn Clock>,
    config: MatchmakerConfig,
    counters: Counters,
}

/// Concurrent room registry, lobby directory, and quick-match queue.
///
/// Clone shares the same tables. Worker threads can call methods at once.
#[derive(Clone)]
pub struct Matchmaker {
    inner: Arc<Inner>,
}

impl Matchmaker {
    pub fn new(config: MatchmakerConfig) -> Result<Self, MatchmakerError> {
        Self::with_clock(config, Arc::new(SystemClock::new()))
    }

    pub fn with_clock(
        config: MatchmakerConfig,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, MatchmakerError> {
        config.validate()?;
        Ok(Self {
            inner: Arc::new(Inner {
                rooms: ShardedRooms::new(),
                player_rooms: DashMap::new(),
                open_public: DashMap::new(),
                tickets: DashMap::new(),
                waiting: SegQueue::new(),
                waiting_len: AtomicUsize::new(0),
                clock,
                config,
                counters: Counters::new(),
            }),
        })
    }

    pub fn create_private_room(
        &self,
        host: PlayerId,
        max_players: u8,
    ) -> Result<RoomView, MatchmakerError> {
        self.create_room(host, Visibility::Private, max_players)
    }

    pub fn create_public_room(
        &self,
        host: PlayerId,
        max_players: u8,
    ) -> Result<RoomView, MatchmakerError> {
        self.create_room(host, Visibility::Public, max_players)
    }

    pub fn join(&self, code: RoomCode, player: PlayerId) -> Result<RoomView, MatchmakerError> {
        self.join_inner(code, player, true)
    }

    /// Join using a raw code string. Parsing happens here, at the boundary.
    pub fn join_str(&self, code: &str, player: PlayerId) -> Result<RoomView, MatchmakerError> {
        self.join(RoomCode::parse(code)?, player)
    }

    pub fn leave(&self, code: RoomCode, player: PlayerId) -> Result<(), MatchmakerError> {
        let slot = self.slot(code).ok_or(MatchmakerError::RoomNotFound)?;
        let mut room = slot.lock();
        if room.phase == RoomPhase::Closed {
            return Err(MatchmakerError::RoomNotFound);
        }
        let Some(idx) = room.players.iter().position(|p| *p == player) else {
            return Err(MatchmakerError::NotInRoom);
        };
        let old_phase = room.phase;
        let old_activity = room.last_activity_ms;
        room.players.remove(idx);
        room.last_activity_ms = self.inner.clock.now_ms();
        if room.host == player {
            if let Some(next) = room.players.first().copied() {
                room.host = next;
            }
        }
        self.inner.player_rooms.remove(&player);
        self.inner.counters.leaves.fetch_add(1, Ordering::Relaxed);

        if room.players.is_empty() {
            room.phase = RoomPhase::Closed;
            slot.publish(&room);
            drop(room);
            self.drop_room(code);
            return Ok(());
        }

        slot.publish(&room);
        let new_phase = room.phase;
        let new_activity = room.last_activity_ms;
        self.sync_open_public(&room);
        drop(room);
        self.inner
            .rooms
            .reindex(code, old_phase, old_activity, new_phase, new_activity);
        Ok(())
    }

    /// O(1) lookup by 4-letter code.
    pub fn lookup(&self, code: RoomCode) -> Option<RoomView> {
        self.inner.counters.lookups.fetch_add(1, Ordering::Relaxed);
        let slot = self.slot(code)?;
        let room = slot.lock();
        if room.phase == RoomPhase::Closed {
            None
        } else {
            Some(room.view())
        }
    }

    pub fn lookup_str(&self, code: &str) -> Result<Option<RoomView>, MatchmakerError> {
        Ok(self.lookup(RoomCode::parse(code)?))
    }

    pub fn heartbeat(&self, code: RoomCode) -> Result<(), MatchmakerError> {
        let slot = self.slot(code).ok_or(MatchmakerError::RoomNotFound)?;
        let mut room = slot.lock();
        if room.phase == RoomPhase::Closed {
            return Err(MatchmakerError::RoomNotFound);
        }
        let old_phase = room.phase;
        let old_activity = room.last_activity_ms;
        room.last_activity_ms = self.inner.clock.now_ms();
        slot.publish(&room);
        let new_activity = room.last_activity_ms;
        drop(room);
        self.inner
            .rooms
            .reindex(code, old_phase, old_activity, old_phase, new_activity);
        Ok(())
    }

    pub fn start(&self, code: RoomCode, host: PlayerId) -> Result<RoomView, MatchmakerError> {
        let slot = self.slot(code).ok_or(MatchmakerError::RoomNotFound)?;
        let mut room = slot.lock();
        if room.phase == RoomPhase::Closed {
            return Err(MatchmakerError::RoomNotFound);
        }
        if room.host != host {
            return Err(MatchmakerError::NotHost);
        }
        if room.phase != RoomPhase::Lobby {
            return Err(MatchmakerError::RoomNotJoinable);
        }
        if (room.players.len() as u8) < crate::types::MIN_PLAYERS {
            return Err(MatchmakerError::InvalidPlayerCount);
        }
        let old_phase = room.phase;
        let old_activity = room.last_activity_ms;
        room.phase = RoomPhase::InProgress;
        room.last_activity_ms = self.inner.clock.now_ms();
        slot.publish(&room);
        let new_activity = room.last_activity_ms;
        self.inner.open_public.remove(&code);
        let view = room.view();
        drop(room);
        self.inner.rooms.reindex(
            code,
            old_phase,
            old_activity,
            RoomPhase::InProgress,
            new_activity,
        );
        Ok(view)
    }

    /// Public lobby directory. Private rooms are omitted.
    pub fn list_public_lobbies(&self) -> Vec<LobbyEntry> {
        let mut out = Vec::new();
        for item in self.inner.open_public.iter() {
            let code = *item.key();
            if let Some(view) = self.lookup_quiet(code) {
                if view.visibility == Visibility::Public
                    && view.phase == RoomPhase::Lobby
                    && view.open_seats > 0
                {
                    out.push(LobbyEntry::from(&view));
                }
            }
        }
        out
    }

    /// Seat the player in an open public lobby, or enqueue them.
    ///
    /// When the queue holds `quick_match_size` waiters, this forms a public room.
    pub fn quick_match(&self, player: PlayerId) -> Result<QuickMatchOutcome, MatchmakerError> {
        if let Some(code) = self.inner.player_rooms.get(&player).map(|c| *c) {
            if let Some(view) = self.lookup_quiet(code) {
                return Ok(QuickMatchOutcome::Seated(view));
            }
        }
        if let Some(ticket) = self.inner.tickets.get(&player).map(|t| *t) {
            match ticket {
                Ticket::Waiting => return Ok(QuickMatchOutcome::Waiting),
                Ticket::Matched(code) => {
                    if let Some(view) = self.lookup_quiet(code) {
                        return Ok(QuickMatchOutcome::Seated(view));
                    }
                }
                Ticket::Cancelled => {
                    self.inner.tickets.insert(player, Ticket::Waiting);
                    return Ok(QuickMatchOutcome::Waiting);
                }
            }
        }

        if let Some(view) = self.try_seat_open_public(player)? {
            return Ok(QuickMatchOutcome::Seated(view));
        }

        self.enqueue(player)?;
        self.try_form_matches();
        self.poll_quick_match(player)
    }

    pub fn poll_quick_match(&self, player: PlayerId) -> Result<QuickMatchOutcome, MatchmakerError> {
        if let Some(code) = self.inner.player_rooms.get(&player).map(|c| *c) {
            if let Some(view) = self.lookup_quiet(code) {
                return Ok(QuickMatchOutcome::Seated(view));
            }
        }
        match self.inner.tickets.get(&player).map(|t| *t) {
            Some(Ticket::Waiting) => Ok(QuickMatchOutcome::Waiting),
            Some(Ticket::Matched(code)) => {
                if let Some(view) = self.lookup_quiet(code) {
                    Ok(QuickMatchOutcome::Seated(view))
                } else {
                    Err(MatchmakerError::RoomNotFound)
                }
            }
            Some(Ticket::Cancelled) | None => Err(MatchmakerError::NotQueued),
        }
    }

    pub fn cancel_quick_match(&self, player: PlayerId) -> Result<(), MatchmakerError> {
        match self.inner.tickets.get(&player).map(|t| *t) {
            Some(Ticket::Waiting) => {
                self.inner.tickets.insert(player, Ticket::Cancelled);
                Ok(())
            }
            Some(Ticket::Matched(_)) => Err(MatchmakerError::AlreadyInRoom),
            Some(Ticket::Cancelled) | None => Err(MatchmakerError::NotQueued),
        }
    }

    /// Drop idle lobbies, empty rooms, and abandoned in-progress tables.
    ///
    /// Walks per-shard idle indexes. Live rooms stay off the scan path.
    pub fn evict_idle(&self) -> usize {
        let now = self.inner.clock.now_ms();
        let idle_ttl = self.inner.config.idle_ttl_ms;
        let abandoned_ttl = self.inner.config.abandoned_ttl_ms;
        let victims = self
            .inner
            .rooms
            .expired_candidates(now, idle_ttl, abandoned_ttl);
        let mut evicted = 0;
        for code in victims {
            if self.evict_one(code, now, idle_ttl, abandoned_ttl) {
                evicted += 1;
            }
        }
        evicted
    }

    pub fn stats(&self) -> MatchmakerStats {
        MatchmakerStats {
            rooms: self.inner.rooms.len(),
            open_public: self.inner.open_public.len(),
            queued: self.inner.waiting_len.load(Ordering::Relaxed),
            creates: self.inner.counters.creates.load(Ordering::Relaxed),
            joins: self.inner.counters.joins.load(Ordering::Relaxed),
            lookups: self.inner.counters.lookups.load(Ordering::Relaxed),
            leaves: self.inner.counters.leaves.load(Ordering::Relaxed),
            evictions: self.inner.counters.evictions.load(Ordering::Relaxed),
            matches_formed: self.inner.counters.matches_formed.load(Ordering::Relaxed),
        }
    }

    pub fn room_count(&self) -> usize {
        self.inner.rooms.len()
    }

    /// Background sweeper. Drop the handle's matchmaker clone to keep the
    /// process alive; call [`Sweeper::stop`] to join the thread.
    pub fn spawn_sweeper(&self, interval: Duration) -> Sweeper {
        let matcher = self.clone();
        let stop = Arc::new(AtomicUsize::new(0));
        let stop_flag = Arc::clone(&stop);
        let join = thread::spawn(move || {
            while stop_flag.load(Ordering::Relaxed) == 0 {
                matcher.evict_idle();
                matcher.try_form_matches();
                thread::sleep(interval);
            }
        });
        Sweeper {
            stop,
            join: Some(join),
        }
    }

    fn create_room(
        &self,
        host: PlayerId,
        visibility: Visibility,
        max_players: u8,
    ) -> Result<RoomView, MatchmakerError> {
        let max_players = validate_max_players(max_players)?;
        if self.inner.tickets.get(&host).map(|t| *t) == Some(Ticket::Waiting) {
            return Err(MatchmakerError::PlayerQueued);
        }
        if self.inner.player_rooms.contains_key(&host) {
            return Err(MatchmakerError::AlreadyInRoom);
        }

        let now = self.inner.clock.now_ms();
        let mut inserted = None;
        for _ in 0..CODE_ATTEMPTS {
            let code = random_code();
            let room = Room {
                code,
                visibility,
                phase: RoomPhase::Lobby,
                host,
                max_players,
                players: vec![host],
                created_at_ms: now,
                last_activity_ms: now,
            };
            let view = room.view();
            if self
                .inner
                .rooms
                .insert_new(Arc::new(RoomSlot::new(room)), &view)
            {
                inserted = Some(view);
                break;
            }
        }

        let Some(view) = inserted else {
            return Err(MatchmakerError::CodeSpaceExhausted);
        };

        match self.inner.player_rooms.entry(host) {
            Entry::Occupied(_) => {
                self.drop_room(view.code);
                return Err(MatchmakerError::AlreadyInRoom);
            }
            Entry::Vacant(vacant) => {
                vacant.insert(view.code);
            }
        }
        if visibility == Visibility::Public {
            self.inner.open_public.insert(view.code, ());
        }
        self.inner.counters.creates.fetch_add(1, Ordering::Relaxed);
        Ok(view)
    }

    fn join_inner(
        &self,
        code: RoomCode,
        player: PlayerId,
        count_stats: bool,
    ) -> Result<RoomView, MatchmakerError> {
        if self.inner.tickets.get(&player).map(|t| *t) == Some(Ticket::Waiting) {
            return Err(MatchmakerError::PlayerQueued);
        }
        if let Some(existing) = self.inner.player_rooms.get(&player).map(|c| *c) {
            if existing == code {
                return self.lookup_quiet(code).ok_or(MatchmakerError::RoomNotFound);
            }
            return Err(MatchmakerError::AlreadyInRoom);
        }

        let slot = self.slot(code).ok_or(MatchmakerError::RoomNotFound)?;
        let mut room = slot.lock();
        if room.phase == RoomPhase::Closed || !self.inner.rooms.contains(code) {
            return Err(MatchmakerError::RoomNotFound);
        }
        if room.phase != RoomPhase::Lobby {
            return Err(MatchmakerError::RoomNotJoinable);
        }
        if room.players.contains(&player) {
            return Ok(room.view());
        }
        if (room.players.len() as u8) >= room.max_players {
            return Err(MatchmakerError::RoomFull);
        }

        match self.inner.player_rooms.entry(player) {
            Entry::Occupied(_) => return Err(MatchmakerError::AlreadyInRoom),
            Entry::Vacant(vacant) => {
                vacant.insert(code);
            }
        }

        let old_phase = room.phase;
        let old_activity = room.last_activity_ms;
        room.players.push(player);
        room.last_activity_ms = self.inner.clock.now_ms();
        slot.publish(&room);
        let new_phase = room.phase;
        let new_activity = room.last_activity_ms;
        self.sync_open_public(&room);
        let view = room.view();
        drop(room);
        self.inner
            .rooms
            .reindex(code, old_phase, old_activity, new_phase, new_activity);
        if count_stats {
            self.inner.counters.joins.fetch_add(1, Ordering::Relaxed);
        }
        Ok(view)
    }

    fn enqueue(&self, player: PlayerId) -> Result<(), MatchmakerError> {
        if self.inner.player_rooms.contains_key(&player) {
            return Err(MatchmakerError::AlreadyInRoom);
        }
        match self.inner.tickets.entry(player) {
            Entry::Occupied(mut occupied) => match *occupied.get() {
                Ticket::Waiting => Err(MatchmakerError::PlayerQueued),
                Ticket::Matched(_) => Err(MatchmakerError::AlreadyInRoom),
                Ticket::Cancelled => {
                    // The original queue entry is still present until drain pops it.
                    occupied.insert(Ticket::Waiting);
                    Ok(())
                }
            },
            Entry::Vacant(vacant) => {
                vacant.insert(Ticket::Waiting);
                self.inner.waiting.push(player);
                self.inner.waiting_len.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
        }
    }

    fn try_seat_open_public(&self, player: PlayerId) -> Result<Option<RoomView>, MatchmakerError> {
        let codes: Vec<RoomCode> = self.inner.open_public.iter().map(|e| *e.key()).collect();
        for code in codes {
            match self.join_inner(code, player, true) {
                Ok(view) => return Ok(Some(view)),
                Err(MatchmakerError::AlreadyInRoom) | Err(MatchmakerError::PlayerQueued) => {
                    return Err(MatchmakerError::AlreadyInRoom);
                }
                Err(_) => continue,
            }
        }
        Ok(None)
    }

    fn try_form_matches(&self) {
        let size = self.inner.config.quick_match_size as usize;
        loop {
            if self.live_waiting() < size {
                return;
            }
            let Some(group) = self.drain_waiting(size) else {
                return;
            };
            if let Err(_err) = self.seat_group(&group) {
                for player in group {
                    let _ = self.enqueue(player);
                }
                return;
            }
        }
    }

    fn live_waiting(&self) -> usize {
        self.inner.waiting_len.load(Ordering::Relaxed)
    }

    fn drain_waiting(&self, size: usize) -> Option<Vec<PlayerId>> {
        let mut group = Vec::with_capacity(size);
        while group.len() < size {
            let Some(player) = self.inner.waiting.pop() else {
                break;
            };
            self.inner.waiting_len.fetch_sub(1, Ordering::Relaxed);
            match self.inner.tickets.get(&player).map(|t| *t) {
                Some(Ticket::Waiting) => {
                    if !group.contains(&player) {
                        group.push(player);
                    }
                }
                Some(Ticket::Cancelled) | None => {
                    self.inner.tickets.remove(&player);
                }
                Some(Ticket::Matched(_)) => {}
            }
        }
        if group.len() < size {
            for player in group {
                self.inner.waiting.push(player);
                self.inner.waiting_len.fetch_add(1, Ordering::Relaxed);
            }
            return None;
        }
        Some(group)
    }

    fn seat_group(&self, group: &[PlayerId]) -> Result<RoomView, MatchmakerError> {
        let host = group[0];
        for player in group {
            self.inner.tickets.remove(player);
        }
        let view = self.create_public_room(host, self.inner.config.default_max_players)?;
        for player in group.iter().skip(1) {
            self.join_inner(view.code, *player, true)?;
        }
        for player in group {
            self.inner
                .tickets
                .insert(*player, Ticket::Matched(view.code));
        }
        self.inner
            .counters
            .matches_formed
            .fetch_add(1, Ordering::Relaxed);
        self.lookup_quiet(view.code)
            .ok_or(MatchmakerError::RoomNotFound)
    }

    fn evict_one(&self, code: RoomCode, now: u64, idle_ttl_ms: u64, abandoned_ttl_ms: u64) -> bool {
        let Some(slot) = self.slot(code) else {
            return false;
        };
        let mut room = slot.lock();
        if room.phase == RoomPhase::Closed {
            return false;
        }
        if !room.should_evict(now, idle_ttl_ms, abandoned_ttl_ms) {
            return false;
        }
        let players = room.players.clone();
        room.phase = RoomPhase::Closed;
        room.players.clear();
        slot.publish(&room);
        drop(room);
        for player in players {
            if self.inner.player_rooms.get(&player).map(|c| *c) == Some(code) {
                self.inner.player_rooms.remove(&player);
            }
            if let Some(ticket) = self.inner.tickets.get(&player).map(|t| *t) {
                if ticket == Ticket::Matched(code) {
                    self.inner.tickets.remove(&player);
                }
            }
        }
        self.drop_room(code);
        self.inner
            .counters
            .evictions
            .fetch_add(1, Ordering::Relaxed);
        true
    }

    fn drop_room(&self, code: RoomCode) {
        self.inner.rooms.remove(code);
        self.inner.open_public.remove(&code);
    }

    fn sync_open_public(&self, room: &Room) {
        if room.is_open_public_lobby() {
            self.inner.open_public.insert(room.code, ());
        } else {
            self.inner.open_public.remove(&room.code);
        }
    }

    fn slot(&self, code: RoomCode) -> Option<Arc<RoomSlot>> {
        self.inner.rooms.get(code)
    }

    fn lookup_quiet(&self, code: RoomCode) -> Option<RoomView> {
        let slot = self.slot(code)?;
        let room = slot.lock();
        if room.phase == RoomPhase::Closed {
            None
        } else {
            Some(room.view())
        }
    }
}

/// Handle for the optional background eviction thread.
pub struct Sweeper {
    stop: Arc<AtomicUsize>,
    join: Option<JoinHandle<()>>,
}

impl Sweeper {
    pub fn stop(mut self) {
        self.stop.store(1, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for Sweeper {
    fn drop(&mut self) {
        self.stop.store(1, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn random_code() -> RoomCode {
    let mut rng = rand::thread_rng();
    let mut bytes = [0u8; 4];
    for b in &mut bytes {
        *b = b'A' + rng.gen_range(0..26);
    }
    RoomCode::from_random_bytes(bytes)
}
