use super::types::*;

pub fn apply(mut game: Game, seat: usize, command: Command) -> Result<Game, Reject> {
    if seat >= game.players.len() {
        return Err(Reject::NotAllowed);
    }
    match command {
        Command::Income => declare(&mut game, seat, Action::Income)?,
        Command::ForeignAid => declare(&mut game, seat, Action::ForeignAid)?,
        Command::Coup { target } => declare(&mut game, seat, Action::Coup { target })?,
        Command::Tax => declare(&mut game, seat, Action::Tax)?,
        Command::Assassinate { target } => {
            declare(&mut game, seat, Action::Assassinate { target })?
        }
        Command::Steal { target } => declare(&mut game, seat, Action::Steal { target })?,
        Command::Exchange => declare(&mut game, seat, Action::Exchange)?,
        Command::Challenge => challenge(&mut game, seat)?,
        Command::Pass => pass(&mut game, seat)?,
        Command::Block { role } => block(&mut game, seat, role)?,
        Command::Prove { hidden_index } => prove(&mut game, seat, hidden_index)?,
        Command::Concede => concede(&mut game, seat)?,
        Command::Reveal { hidden_index } => reveal(&mut game, seat, hidden_index)?,
        Command::Keep { indices } => keep(&mut game, seat, indices)?,
    }
    settle(&mut game);
    game.assert_invariants();
    Ok(game)
}

fn declare(game: &mut Game, seat: usize, action: Action) -> Result<(), Reject> {
    let actor = match game.phase {
        Phase::AwaitingAction { actor } => actor,
        _ => return Err(Reject::WrongPhase),
    };
    if seat != actor {
        return Err(Reject::NotYourTurn);
    }
    if !game.players[seat].alive() {
        return Err(Reject::NotAllowed);
    }
    if game.players[seat].coins >= 10 && !matches!(action, Action::Coup { .. }) {
        return Err(Reject::MustCoup);
    }
    if let Some(target) = action.target() {
        if target == seat || target >= game.players.len() || !game.players[target].alive() {
            return Err(Reject::BadTarget);
        }
    }
    let cost = action.cost();
    if game.players[seat].coins < cost {
        return Err(Reject::InsufficientCoins);
    }
    if cost > 0 {
        game.players[seat].coins -= cost;
        game.treasury += cost;
    }
    let name = game.players[seat].name.clone();
    match &action {
        Action::Income => game.push_log(format!("{name} takes Income.")),
        Action::ForeignAid => game.push_log(format!("{name} asks for Foreign Aid.")),
        Action::Coup { target } => {
            let t = game.players[*target].name.clone();
            game.push_log(format!("{name} launches a Coup against {t}."));
        }
        Action::Tax => game.push_log(format!("{name} claims Duke and takes Tax.")),
        Action::Assassinate { target } => {
            let t = game.players[*target].name.clone();
            game.push_log(format!("{name} claims Assassin and targets {t}."));
        }
        Action::Steal { target } => {
            let t = game.players[*target].name.clone();
            game.push_log(format!("{name} claims Captain and steals from {t}."));
        }
        Action::Exchange => game.push_log(format!("{name} claims Ambassador and exchanges.")),
    }
    if action.actor_claim().is_some() {
        open_action_challenge(game, seat, action);
    } else if matches!(action, Action::ForeignAid) {
        open_block(game, seat, action);
    } else {
        resolve_action(game, seat, action);
    }
    Ok(())
}

fn open_action_challenge(game: &mut Game, actor: usize, action: Action) {
    let pending = others_living(game, actor);
    if pending.is_empty() {
        after_action_stood(game, actor, action);
        return;
    }
    game.phase = Phase::AwaitingActionChallenge {
        actor,
        action,
        pending,
    };
}

fn open_block(game: &mut Game, actor: usize, action: Action) {
    let pending = blockers(game, actor, &action);
    if pending.is_empty() {
        resolve_action(game, actor, action);
        return;
    }
    game.phase = Phase::AwaitingBlock {
        actor,
        action,
        pending,
    };
}

fn after_action_stood(game: &mut Game, actor: usize, action: Action) {
    if matches!(
        action,
        Action::ForeignAid | Action::Assassinate { .. } | Action::Steal { .. }
    ) {
        open_block(game, actor, action);
    } else {
        resolve_action(game, actor, action);
    }
}

fn challenge(game: &mut Game, seat: usize) -> Result<(), Reject> {
    match game.phase.clone() {
        Phase::AwaitingActionChallenge {
            actor,
            action,
            pending,
        } => {
            if !pending.contains(&seat) {
                return Err(Reject::NotAllowed);
            }
            let role = action.actor_claim().ok_or(Reject::NotAllowed)?;
            let challenger = game.players[seat].name.clone();
            let claimant = game.players[actor].name.clone();
            game.push_log(format!(
                "{challenger} challenges {claimant}'s {} claim.",
                role.label()
            ));
            game.phase = Phase::AwaitingProve {
                claimant: actor,
                role,
                challenger: seat,
                source: ClaimSource::Action,
                actor,
                action,
                block: None,
            };
            Ok(())
        }
        Phase::AwaitingBlockChallenge {
            actor,
            action,
            block,
            pending,
        } => {
            if !pending.contains(&seat) {
                return Err(Reject::NotAllowed);
            }
            let challenger = game.players[seat].name.clone();
            let claimant = game.players[block.player].name.clone();
            game.push_log(format!(
                "{challenger} challenges {claimant}'s {} block.",
                block.role.label()
            ));
            game.phase = Phase::AwaitingProve {
                claimant: block.player,
                role: block.role,
                challenger: seat,
                source: ClaimSource::Block,
                actor,
                action,
                block: Some(block),
            };
            Ok(())
        }
        _ => Err(Reject::WrongPhase),
    }
}

fn pass(game: &mut Game, seat: usize) -> Result<(), Reject> {
    match &mut game.phase {
        Phase::AwaitingActionChallenge { pending, .. }
        | Phase::AwaitingBlock { pending, .. }
        | Phase::AwaitingBlockChallenge { pending, .. } => {
            if !pending.contains(&seat) {
                return Err(Reject::NotAllowed);
            }
            pending.retain(|p| *p != seat);
        }
        _ => return Err(Reject::WrongPhase),
    }
    if pending_empty(&game.phase) {
        close_window(game);
    }
    Ok(())
}

fn pending_empty(phase: &Phase) -> bool {
    match phase {
        Phase::AwaitingActionChallenge { pending, .. }
        | Phase::AwaitingBlock { pending, .. }
        | Phase::AwaitingBlockChallenge { pending, .. } => pending.is_empty(),
        _ => false,
    }
}

fn close_window(game: &mut Game) {
    match game.phase.clone() {
        Phase::AwaitingActionChallenge { actor, action, .. } => {
            after_action_stood(game, actor, action);
        }
        Phase::AwaitingBlock { actor, action, .. } => {
            resolve_action(game, actor, action);
        }
        Phase::AwaitingBlockChallenge { actor, action, .. } => {
            let name = game.players[actor].name.clone();
            game.push_log(format!("{name}'s {} is blocked.", action.label()));
            next_turn(game, actor);
        }
        _ => {}
    }
}

fn block(game: &mut Game, seat: usize, role: Role) -> Result<(), Reject> {
    let Phase::AwaitingBlock {
        actor,
        action,
        pending,
    } = game.phase.clone()
    else {
        return Err(Reject::WrongPhase);
    };
    if !pending.contains(&seat) {
        return Err(Reject::NotAllowed);
    }
    if !legal_block_role(&action, role) {
        return Err(Reject::NotAllowed);
    }
    let blocker = game.players[seat].name.clone();
    game.push_log(format!(
        "{blocker} claims {} and blocks {}.",
        role.label(),
        action.label()
    ));
    let challenge_pending = others_living(game, seat);
    let claim = BlockClaim { player: seat, role };
    if challenge_pending.is_empty() {
        game.push_log(format!(
            "{}'s {} is blocked.",
            game.players[actor].name,
            action.label()
        ));
        next_turn(game, actor);
    } else {
        game.phase = Phase::AwaitingBlockChallenge {
            actor,
            action,
            block: claim,
            pending: challenge_pending,
        };
    }
    Ok(())
}

fn prove(game: &mut Game, seat: usize, hidden_index: usize) -> Result<(), Reject> {
    let Phase::AwaitingProve {
        claimant,
        role,
        challenger,
        source,
        actor,
        action,
        block,
    } = game.phase.clone()
    else {
        return Err(Reject::WrongPhase);
    };
    if seat != claimant {
        return Err(Reject::NotYourTurn);
    }
    if hidden_index >= game.players[seat].hidden.len() {
        return Err(Reject::BadCard);
    }
    if game.players[seat].hidden[hidden_index] != role {
        return Err(Reject::BadCard);
    }
    let shown = game.players[seat].hidden.remove(hidden_index);
    game.deck.push(shown);
    game.shuffle_deck();
    if let Some(drawn) = game.deck.pop() {
        game.players[seat].hidden.push(drawn);
    }
    let claimant_name = game.players[seat].name.clone();
    game.push_log(format!(
        "{claimant_name} proves {} and redraws.",
        role.label()
    ));
    let then = match source {
        ClaimSource::Action => {
            if matches!(
                action,
                Action::ForeignAid | Action::Assassinate { .. } | Action::Steal { .. }
            ) {
                AfterLoss::OpenBlock { action, actor }
            } else {
                AfterLoss::Resolve { action, actor }
            }
        }
        ClaimSource::Block => AfterLoss::CancelAction { actor },
    };
    let _ = block;
    lose_influence(game, challenger, then);
    Ok(())
}

fn concede(game: &mut Game, seat: usize) -> Result<(), Reject> {
    let Phase::AwaitingProve {
        claimant,
        source,
        actor,
        action,
        ..
    } = game.phase.clone()
    else {
        return Err(Reject::WrongPhase);
    };
    if seat != claimant {
        return Err(Reject::NotYourTurn);
    }
    let name = game.players[seat].name.clone();
    game.push_log(format!("{name} fails the challenge."));
    let then = match source {
        ClaimSource::Action => {
            if matches!(action, Action::Assassinate { .. }) {
                refund(game, actor, 3);
            }
            AfterLoss::CancelAction { actor }
        }
        ClaimSource::Block => AfterLoss::Resolve { action, actor },
    };
    lose_influence(game, claimant, then);
    Ok(())
}

fn reveal(game: &mut Game, seat: usize, hidden_index: usize) -> Result<(), Reject> {
    let Phase::AwaitingInfluenceLoss { player, then } = game.phase.clone() else {
        return Err(Reject::WrongPhase);
    };
    if seat != player {
        return Err(Reject::NotYourTurn);
    }
    if hidden_index >= game.players[seat].hidden.len() {
        return Err(Reject::BadCard);
    }
    flip(game, seat, hidden_index);
    continue_after(game, then);
    Ok(())
}

fn keep(game: &mut Game, seat: usize, indices: Vec<usize>) -> Result<(), Reject> {
    let Phase::AwaitingExchange { player, drawn } = game.phase.clone() else {
        return Err(Reject::WrongPhase);
    };
    if seat != player {
        return Err(Reject::NotYourTurn);
    }
    let mut pool = game.players[seat].hidden.clone();
    pool.extend(drawn);
    let keep_n = game.players[seat].hidden.len();
    if indices.len() != keep_n {
        return Err(Reject::BadExchange);
    }
    let mut seen = vec![false; pool.len()];
    let mut kept = Vec::new();
    for idx in &indices {
        if *idx >= pool.len() || seen[*idx] {
            return Err(Reject::BadExchange);
        }
        seen[*idx] = true;
        kept.push(pool[*idx]);
    }
    for (i, role) in pool.into_iter().enumerate() {
        if !seen[i] {
            game.deck.push(role);
        }
    }
    game.shuffle_deck();
    game.players[seat].hidden = kept;
    let name = game.players[seat].name.clone();
    game.push_log(format!("{name} returns two cards to the Court."));
    next_turn(game, seat);
    Ok(())
}

fn resolve_action(game: &mut Game, actor: usize, action: Action) {
    match action {
        Action::Income => {
            take_from_treasury(game, actor, 1);
            next_turn(game, actor);
        }
        Action::ForeignAid => {
            take_from_treasury(game, actor, 2);
            next_turn(game, actor);
        }
        Action::Tax => {
            take_from_treasury(game, actor, 3);
            next_turn(game, actor);
        }
        Action::Coup { target } => {
            lose_influence(game, target, AfterLoss::NextTurn { actor });
        }
        Action::Assassinate { target } => {
            if game.players[target].alive() {
                lose_influence(game, target, AfterLoss::NextTurn { actor });
            } else {
                next_turn(game, actor);
            }
        }
        Action::Steal { target } => {
            let take = game.players[target].coins.min(2);
            game.players[target].coins -= take;
            game.players[actor].coins += take;
            let a = game.players[actor].name.clone();
            let t = game.players[target].name.clone();
            game.push_log(format!("{a} takes {take} from {t}."));
            next_turn(game, actor);
        }
        Action::Exchange => {
            let mut drawn = Vec::new();
            for _ in 0..2 {
                if let Some(card) = game.deck.pop() {
                    drawn.push(card);
                }
            }
            game.phase = Phase::AwaitingExchange {
                player: actor,
                drawn,
            };
        }
    }
}

fn take_from_treasury(game: &mut Game, actor: usize, want: u8) {
    let take = game.treasury.min(want);
    game.treasury -= take;
    game.players[actor].coins += take;
}

fn refund(game: &mut Game, actor: usize, amount: u8) {
    let give = game.treasury.min(amount);
    game.treasury -= give;
    game.players[actor].coins += give;
    let name = game.players[actor].name.clone();
    game.push_log(format!("{name} recovers {give} coins."));
}

fn lose_influence(game: &mut Game, player: usize, then: AfterLoss) {
    if !game.players[player].alive() {
        continue_after(game, then);
        return;
    }
    if game.players[player].hidden.len() == 1 {
        flip(game, player, 0);
        continue_after(game, then);
        return;
    }
    game.phase = Phase::AwaitingInfluenceLoss { player, then };
}

fn flip(game: &mut Game, player: usize, hidden_index: usize) {
    let role = game.players[player].hidden.remove(hidden_index);
    game.players[player].revealed.push(role);
    let name = game.players[player].name.clone();
    game.push_log(format!("{name} reveals {}.", role.label()));
    if !game.players[player].alive() {
        let returned = game.players[player].coins;
        game.players[player].coins = 0;
        game.treasury += returned;
        game.push_log(format!("{name} is exiled."));
    }
}

fn continue_after(game: &mut Game, then: AfterLoss) {
    if let Some(winner) = game.winner() {
        let name = game.players[winner].name.clone();
        game.push_log(format!("{name} holds the court."));
        game.phase = Phase::GameOver { winner };
        return;
    }
    match then {
        AfterLoss::NextTurn { actor } => next_turn(game, actor),
        AfterLoss::OpenBlock { action, actor } => open_block(game, actor, action),
        AfterLoss::Resolve { action, actor } => resolve_action(game, actor, action),
        AfterLoss::CancelAction { actor } => next_turn(game, actor),
        AfterLoss::FinishAssassination { actor, target } => {
            if game.players[target].alive() {
                lose_influence(game, target, AfterLoss::NextTurn { actor });
            } else {
                next_turn(game, actor);
            }
        }
    }
}

fn next_turn(game: &mut Game, from: usize) {
    if let Some(winner) = game.winner() {
        let name = game.players[winner].name.clone();
        game.push_log(format!("{name} holds the court."));
        game.phase = Phase::GameOver { winner };
        return;
    }
    let actor = game.next_living(from);
    game.phase = Phase::AwaitingAction { actor };
}

fn settle(game: &mut Game) {
    while let Phase::AwaitingInfluenceLoss { player, then } = game.phase.clone() {
        if game.players[player].hidden.len() == 1 {
            flip(game, player, 0);
            continue_after(game, then);
            continue;
        }
        if !game.players[player].alive() {
            continue_after(game, then);
            continue;
        }
        break;
    }
}

fn others_living(game: &Game, seat: usize) -> Vec<usize> {
    game.living().into_iter().filter(|i| *i != seat).collect()
}

fn blockers(game: &Game, actor: usize, action: &Action) -> Vec<usize> {
    match action {
        Action::ForeignAid => others_living(game, actor),
        Action::Assassinate { target } | Action::Steal { target } => {
            if game.players[*target].alive() {
                vec![*target]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

fn legal_block_role(action: &Action, role: Role) -> bool {
    match action {
        Action::ForeignAid => role == Role::Duke,
        Action::Assassinate { .. } => role == Role::Contessa,
        Action::Steal { .. } => role == Role::Captain || role == Role::Ambassador,
        _ => false,
    }
}
