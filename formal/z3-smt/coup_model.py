"""Z3 SMT encoding of base Coup: state, transitions, economy, and guards.

The encoding follows docs/COUP_RULES_SPEC.md and packages/coup-engine.
Card identity is abstracted to influence counts; roles are tracked only as
claim/block labels. Hidden-card shuffles do not affect the proved invariants.
"""

from __future__ import annotations

from dataclasses import dataclass, field, replace
from typing import Iterable, Sequence

from z3 import (
    And,
    ArithRef,
    BoolRef,
    If,
    Int,
    IntVal,
    Not,
    Or,
    Sum,
    sat,
)

# Player counts supported by the engine.
MIN_PLAYERS = 2
MAX_PLAYERS = 6

CARD_COUNT = 15
COPIES_PER_ROLE = 3
DEFAULT_BANK = 50
STARTING_INFLUENCE = 2
COUP_COST = 7
ASSASSINATE_COST = 3
MUST_COUP_COINS = 10
INCOME_AMOUNT = 1
FOREIGN_AID_AMOUNT = 2
TAX_AMOUNT = 3
STEAL_AMOUNT = 2

# Phases
PH_ACTION = 0
PH_ACTION_CHALLENGE = 1
PH_PROVE = 2
PH_BLOCK = 3
PH_BLOCK_CHALLENGE = 4
PH_LOSE = 5
PH_EXCHANGE = 6
PH_OVER = 7
PHASE_COUNT = 8

PHASE_NAMES = {
    PH_ACTION: "awaitAction",
    PH_ACTION_CHALLENGE: "awaitActionChallenge",
    PH_PROVE: "awaitProve",
    PH_BLOCK: "awaitBlock",
    PH_BLOCK_CHALLENGE: "awaitBlockChallenge",
    PH_LOSE: "awaitLoseInfluence",
    PH_EXCHANGE: "awaitExchange",
    PH_OVER: "gameOver",
}

# Actions
ACT_NONE = -1
ACT_INCOME = 0
ACT_FOREIGN_AID = 1
ACT_COUP = 2
ACT_TAX = 3
ACT_ASSASSINATE = 4
ACT_STEAL = 5
ACT_EXCHANGE = 6

ACTION_NAMES = {
    ACT_INCOME: "income",
    ACT_FOREIGN_AID: "foreignAid",
    ACT_COUP: "coup",
    ACT_TAX: "tax",
    ACT_ASSASSINATE: "assassinate",
    ACT_STEAL: "steal",
    ACT_EXCHANGE: "exchange",
}

# Roles
ROLE_NONE = -1
ROLE_DUKE = 0
ROLE_ASSASSIN = 1
ROLE_CAPTAIN = 2
ROLE_AMBASSADOR = 3
ROLE_CONTESSA = 4

ROLE_NAMES = {
    ROLE_DUKE: "duke",
    ROLE_ASSASSIN: "assassin",
    ROLE_CAPTAIN: "captain",
    ROLE_AMBASSADOR: "ambassador",
    ROLE_CONTESSA: "contessa",
}

# Commands
CMD_INCOME = 0
CMD_FOREIGN_AID = 1
CMD_COUP = 2
CMD_TAX = 3
CMD_ASSASSINATE = 4
CMD_STEAL = 5
CMD_EXCHANGE = 6
CMD_CHALLENGE = 7
CMD_PASS = 8
CMD_BLOCK = 9
CMD_PROVE = 10
CMD_CONCEDE = 11
CMD_REVEAL = 12
CMD_RETURN = 13
CMD_COUNT = 14

CMD_NAMES = {
    CMD_INCOME: "income",
    CMD_FOREIGN_AID: "foreignAid",
    CMD_COUP: "coup",
    CMD_TAX: "tax",
    CMD_ASSASSINATE: "assassinate",
    CMD_STEAL: "steal",
    CMD_EXCHANGE: "exchange",
    CMD_CHALLENGE: "challenge",
    CMD_PASS: "pass",
    CMD_BLOCK: "block",
    CMD_PROVE: "prove",
    CMD_CONCEDE: "concede",
    CMD_REVEAL: "reveal",
    CMD_RETURN: "returnCards",
}

ACTION_COMMANDS = (
    CMD_INCOME,
    CMD_FOREIGN_AID,
    CMD_COUP,
    CMD_TAX,
    CMD_ASSASSINATE,
    CMD_STEAL,
    CMD_EXCHANGE,
)

# Challenge source
SRC_ACTION = 0
SRC_BLOCK = 1

# Continuations after losing influence
CONT_END = 0
CONT_OPEN_BLOCK = 1
CONT_RESOLVE = 2
CONT_CANCEL = 3
CONT_BLOCK_OK = 4
CONT_AFTER_FAILED_BLOCK = 5

NONE = -1


def zmin(a: ArithRef, b: ArithRef | int) -> ArithRef:
    bb = b if isinstance(b, ArithRef) else IntVal(b)
    return If(a <= bb, a, bb)


def zmax(a: ArithRef, b: ArithRef | int) -> ArithRef:
    bb = b if isinstance(b, ArithRef) else IntVal(b)
    return If(a >= bb, a, bb)


@dataclass(frozen=True)
class Guards:
    """Legal-move guards. Mutation proofs disable one flag at a time."""

    living_only: bool = True
    must_coup: bool = True
    no_self_target: bool = True
    no_self_challenge: bool = True
    require_pending: bool = True
    coup_cost: bool = True
    assassinate_cost: bool = True
    block_eligibility: bool = True
    steal_exact: bool = True
    pay_coup: bool = True
    pay_assassinate: bool = True


DEFAULT_GUARDS = Guards()


@dataclass
class SymState:
    n: int
    prefix: str
    coins: list[ArithRef]
    live: list[ArithRef]
    revealed: list[ArithRef]
    treasury: ArithRef
    bank: ArithRef
    deck: ArithRef
    drawn: ArithRef
    phase: ArithRef
    actor: ArithRef
    turn: ArithRef
    action: ArithRef
    target: ArithRef
    claimed: ArithRef
    claimant: ArithRef
    challenger: ArithRef
    source: ArithRef
    blocker: ArithRef
    pending: list[ArithRef]
    lose_player: ArithRef
    cont: ArithRef
    winner: ArithRef
    assassinate_paid: ArithRef

    def named(self) -> dict[str, ArithRef]:
        out: dict[str, ArithRef] = {
            "treasury": self.treasury,
            "bank": self.bank,
            "deck": self.deck,
            "drawn": self.drawn,
            "phase": self.phase,
            "actor": self.actor,
            "turn": self.turn,
            "action": self.action,
            "target": self.target,
            "claimed": self.claimed,
            "claimant": self.claimant,
            "challenger": self.challenger,
            "source": self.source,
            "blocker": self.blocker,
            "lose_player": self.lose_player,
            "cont": self.cont,
            "winner": self.winner,
            "assassinate_paid": self.assassinate_paid,
        }
        for i in range(self.n):
            out[f"coins_{i}"] = self.coins[i]
            out[f"live_{i}"] = self.live[i]
            out[f"revealed_{i}"] = self.revealed[i]
            out[f"pending_{i}"] = self.pending[i]
        return out


@dataclass
class SymCmd:
    player: ArithRef
    kind: ArithRef
    target: ArithRef
    role: ArithRef
    index: ArithRef


def fresh_state(n: int, prefix: str) -> SymState:
    def ints(name: str) -> list[ArithRef]:
        return [Int(f"{prefix}_{name}_{i}") for i in range(n)]

    return SymState(
        n=n,
        prefix=prefix,
        coins=ints("coins"),
        live=ints("live"),
        revealed=ints("revealed"),
        treasury=Int(f"{prefix}_treasury"),
        bank=Int(f"{prefix}_bank"),
        deck=Int(f"{prefix}_deck"),
        drawn=Int(f"{prefix}_drawn"),
        phase=Int(f"{prefix}_phase"),
        actor=Int(f"{prefix}_actor"),
        turn=Int(f"{prefix}_turn"),
        action=Int(f"{prefix}_action"),
        target=Int(f"{prefix}_target"),
        claimed=Int(f"{prefix}_claimed"),
        claimant=Int(f"{prefix}_claimant"),
        challenger=Int(f"{prefix}_challenger"),
        source=Int(f"{prefix}_source"),
        blocker=Int(f"{prefix}_blocker"),
        pending=ints("pending"),
        lose_player=Int(f"{prefix}_lose_player"),
        cont=Int(f"{prefix}_cont"),
        winner=Int(f"{prefix}_winner"),
        assassinate_paid=Int(f"{prefix}_assassinate_paid"),
    )


def fresh_cmd(prefix: str) -> SymCmd:
    return SymCmd(
        player=Int(f"{prefix}_player"),
        kind=Int(f"{prefix}_kind"),
        target=Int(f"{prefix}_target"),
        role=Int(f"{prefix}_role"),
        index=Int(f"{prefix}_index"),
    )


def select(arr: Sequence[ArithRef], idx: ArithRef) -> ArithRef:
    expr: ArithRef = arr[0]
    for i in range(1, len(arr)):
        expr = If(idx == i, arr[i], expr)
    return expr


def living_count(s: SymState) -> ArithRef:
    return Sum([If(s.live[i] > 0, 1, 0) for i in range(s.n)])


def total_cards(s: SymState) -> ArithRef:
    held = Sum([s.live[i] + s.revealed[i] for i in range(s.n)])
    return held + s.deck + s.drawn


def coin_sum(s: SymState) -> ArithRef:
    return Sum(s.coins) + s.treasury


def next_living(s: SymState, frm: ArithRef) -> ArithRef:
    result: ArithRef = frm
    for step in range(s.n, 0, -1):
        idx = (frm + step) % s.n
        result = If(select(s.live, idx) > 0, idx, result)
    return result


def claimed_role_for_action(action: ArithRef) -> ArithRef:
    return If(
        action == ACT_TAX,
        IntVal(ROLE_DUKE),
        If(
            action == ACT_ASSASSINATE,
            IntVal(ROLE_ASSASSIN),
            If(
                action == ACT_STEAL,
                IntVal(ROLE_CAPTAIN),
                If(action == ACT_EXCHANGE, IntVal(ROLE_AMBASSADOR), IntVal(ROLE_NONE)),
            ),
        ),
    )


def is_blockable(action: ArithRef) -> BoolRef:
    return Or(action == ACT_FOREIGN_AID, action == ACT_STEAL, action == ACT_ASSASSINATE)


def legal_block_role(action: ArithRef, role: ArithRef) -> BoolRef:
    return Or(
        And(action == ACT_FOREIGN_AID, role == ROLE_DUKE),
        And(action == ACT_STEAL, Or(role == ROLE_CAPTAIN, role == ROLE_AMBASSADOR)),
        And(action == ACT_ASSASSINATE, role == ROLE_CONTESSA),
    )


def pending_count(s: SymState) -> ArithRef:
    return Sum([If(s.pending[i] == 1, 1, 0) for i in range(s.n)])


def other_living_pending(s: SymState, except_player: ArithRef) -> list[BoolRef]:
    return [
        And(s.live[i] > 0, except_player != i)
        for i in range(s.n)
    ]


def well_formed_pending_challenge(s: SymState, claimant: ArithRef) -> BoolRef:
    clauses: list[BoolRef] = [pending_count(s) >= 1]
    for i in range(s.n):
        clauses.append(Or(s.pending[i] == 0, s.pending[i] == 1))
        clauses.append(If(s.pending[i] == 1, And(s.live[i] > 0, claimant != i), True))
    return And(clauses)


def well_formed_pending_block(s: SymState) -> BoolRef:
    clauses: list[BoolRef] = [pending_count(s) >= 1]
    for i in range(s.n):
        clauses.append(Or(s.pending[i] == 0, s.pending[i] == 1))
        clauses.append(If(s.pending[i] == 1, s.live[i] > 0, True))
        # Foreign Aid: actor is never a blocker.
        clauses.append(
            If(
                And(s.action == ACT_FOREIGN_AID, s.pending[i] == 1),
                s.actor != i,
                True,
            )
        )
        # Steal / Assassinate: only the target may be pending.
        clauses.append(
            If(
                And(Or(s.action == ACT_STEAL, s.action == ACT_ASSASSINATE), s.pending[i] == 1),
                s.target == i,
                True,
            )
        )
    return And(clauses)


def invariant(s: SymState) -> BoolRef:
    """Inductive state invariant used by the safety proofs."""
    n = s.n
    clauses: list[BoolRef] = [
        s.bank == DEFAULT_BANK,
        s.treasury >= 0,
        s.treasury <= s.bank,
        s.deck >= 0,
        Or(s.drawn == 0, s.drawn == 2),
        If(s.phase == PH_EXCHANGE, s.drawn == 2, s.drawn == 0),
        total_cards(s) == CARD_COUNT,
        total_cards(s) <= CARD_COUNT,
        coin_sum(s) == s.bank,
        s.phase >= 0,
        s.phase < PHASE_COUNT,
        s.actor >= 0,
        s.actor < n,
        s.turn >= 1,
        Or(s.assassinate_paid == 0, s.assassinate_paid == 1),
        If(s.assassinate_paid == 1, s.treasury >= ASSASSINATE_COST, True),
        If(
            s.assassinate_paid == 1,
            Or(
                s.phase == PH_ACTION_CHALLENGE,
                s.phase == PH_PROVE,
                s.phase == PH_BLOCK,
                s.phase == PH_BLOCK_CHALLENGE,
                s.phase == PH_LOSE,
            ),
            True,
        ),
        If(s.assassinate_paid == 1, s.action == ACT_ASSASSINATE, True),
        Or(s.winner == NONE, And(s.winner >= 0, s.winner < n)),
        Or(s.target == NONE, And(s.target >= 0, s.target < n)),
        Or(s.action == ACT_NONE, And(s.action >= ACT_INCOME, s.action <= ACT_EXCHANGE)),
        Or(s.claimed == ROLE_NONE, And(s.claimed >= ROLE_DUKE, s.claimed <= ROLE_CONTESSA)),
        Or(s.claimant == NONE, And(s.claimant >= 0, s.claimant < n)),
        Or(s.challenger == NONE, And(s.challenger >= 0, s.challenger < n)),
        Or(s.blocker == NONE, And(s.blocker >= 0, s.blocker < n)),
        Or(s.lose_player == NONE, And(s.lose_player >= 0, s.lose_player < n)),
        Or(s.source == SRC_ACTION, s.source == SRC_BLOCK),
        s.cont >= CONT_END,
        s.cont <= CONT_AFTER_FAILED_BLOCK,
    ]
    for i in range(n):
        clauses.extend(
            [
                s.coins[i] >= 0,
                s.coins[i] <= s.bank,
                s.live[i] >= 0,
                s.live[i] <= STARTING_INFLUENCE,
                s.revealed[i] >= 0,
                s.revealed[i] <= STARTING_INFLUENCE,
                s.live[i] + s.revealed[i] == STARTING_INFLUENCE,
                If(s.live[i] == 0, s.coins[i] == 0, True),
                Or(s.pending[i] == 0, s.pending[i] == 1),
            ]
        )

    living = living_count(s)
    clauses.append(
        If(
            s.phase == PH_OVER,
            And(living == 1, s.winner >= 0, select(s.live, s.winner) > 0),
            And(living >= 2, select(s.live, s.actor) > 0, s.winner == NONE),
        )
    )

    # Phase well-formedness.
    clauses.append(
        If(
            s.phase == PH_ACTION,
            And(s.action == ACT_NONE, pending_count(s) == 0, s.assassinate_paid == 0),
            True,
        )
    )
    clauses.append(
        If(
            s.phase == PH_ACTION_CHALLENGE,
            And(
                Or(
                    s.action == ACT_TAX,
                    s.action == ACT_ASSASSINATE,
                    s.action == ACT_STEAL,
                    s.action == ACT_EXCHANGE,
                ),
                s.claimed == claimed_role_for_action(s.action),
                well_formed_pending_challenge(s, s.actor),
                If(s.action == ACT_ASSASSINATE, s.assassinate_paid == 1, s.assassinate_paid == 0),
                If(
                    Or(s.action == ACT_ASSASSINATE, s.action == ACT_STEAL),
                    And(
                        s.target >= 0,
                        s.target < n,
                        s.target != s.actor,
                        select(s.live, s.target) > 0,
                    ),
                    True,
                ),
            ),
            True,
        )
    )
    clauses.append(
        If(
            s.phase == PH_BLOCK,
            And(
                is_blockable(s.action),
                well_formed_pending_block(s),
                If(s.action == ACT_ASSASSINATE, s.assassinate_paid == 1, s.assassinate_paid == 0),
                If(
                    Or(s.action == ACT_STEAL, s.action == ACT_ASSASSINATE),
                    And(
                        s.target >= 0,
                        s.target < n,
                        s.target != s.actor,
                        select(s.live, s.target) > 0,
                    ),
                    True,
                ),
            ),
            True,
        )
    )
    clauses.append(
        If(
            s.phase == PH_BLOCK_CHALLENGE,
            And(
                is_blockable(s.action),
                s.blocker >= 0,
                s.blocker < n,
                select(s.live, s.blocker) > 0,
                legal_block_role(s.action, s.claimed),
                well_formed_pending_challenge(s, s.blocker),
                If(s.action == ACT_ASSASSINATE, s.assassinate_paid == 1, s.assassinate_paid == 0),
                If(s.action == ACT_FOREIGN_AID, s.blocker != s.actor, True),
                If(
                    Or(s.action == ACT_STEAL, s.action == ACT_ASSASSINATE),
                    And(s.blocker == s.target, s.target != s.actor, select(s.live, s.target) > 0),
                    True,
                ),
            ),
            True,
        )
    )
    clauses.append(
        If(
            s.phase == PH_PROVE,
            And(
                s.claimant >= 0,
                s.claimant < n,
                s.challenger >= 0,
                s.challenger < n,
                s.claimant != s.challenger,
                select(s.live, s.claimant) > 0,
                select(s.live, s.challenger) > 0,
                Or(s.source == SRC_ACTION, s.source == SRC_BLOCK),
                s.claimed >= ROLE_DUKE,
                s.claimed <= ROLE_CONTESSA,
                pending_count(s) == 0,
                If(
                    s.source == SRC_ACTION,
                    And(
                        s.claimant == s.actor,
                        Or(
                            s.action == ACT_TAX,
                            s.action == ACT_ASSASSINATE,
                            s.action == ACT_STEAL,
                            s.action == ACT_EXCHANGE,
                        ),
                        s.claimed == claimed_role_for_action(s.action),
                        If(
                            s.action == ACT_ASSASSINATE,
                            s.assassinate_paid == 1,
                            s.assassinate_paid == 0,
                        ),
                        If(
                            Or(s.action == ACT_ASSASSINATE, s.action == ACT_STEAL),
                            And(
                                s.target >= 0,
                                s.target < n,
                                s.target != s.actor,
                                select(s.live, s.target) > 0,
                            ),
                            True,
                        ),
                    ),
                    And(
                        is_blockable(s.action),
                        s.claimant == s.blocker,
                        legal_block_role(s.action, s.claimed),
                        If(s.action == ACT_ASSASSINATE, s.assassinate_paid == 1, s.assassinate_paid == 0),
                        If(s.action == ACT_FOREIGN_AID, s.blocker != s.actor, True),
                        If(
                            Or(s.action == ACT_STEAL, s.action == ACT_ASSASSINATE),
                            And(
                                s.target >= 0,
                                s.target < n,
                                s.target != s.actor,
                                s.blocker == s.target,
                                select(s.live, s.target) > 0,
                            ),
                            True,
                        ),
                    ),
                ),
            ),
            True,
        )
    )
    clauses.append(
        If(
            s.phase == PH_LOSE,
            And(
                s.lose_player >= 0,
                s.lose_player < n,
                select(s.live, s.lose_player) >= 1,
                Or(
                    s.cont == CONT_END,
                    s.cont == CONT_OPEN_BLOCK,
                    s.cont == CONT_BLOCK_OK,
                    s.cont == CONT_AFTER_FAILED_BLOCK,
                ),
                pending_count(s) == 0,
                select(s.live, s.actor) > 0,
                If(
                    s.cont == CONT_END,
                    True,
                    Or(
                        s.action == ACT_TAX,
                        s.action == ACT_ASSASSINATE,
                        s.action == ACT_STEAL,
                        s.action == ACT_EXCHANGE,
                        s.action == ACT_FOREIGN_AID,
                        s.action == ACT_COUP,
                    ),
                ),
                If(
                    Or(s.action == ACT_STEAL, s.action == ACT_ASSASSINATE, s.action == ACT_COUP),
                    And(s.target >= 0, s.target < n, s.target != s.actor),
                    True,
                ),
                If(
                    s.cont == CONT_AFTER_FAILED_BLOCK,
                    is_blockable(s.action),
                    True,
                ),
                If(
                    s.cont == CONT_OPEN_BLOCK,
                    And(
                        Or(
                            s.action == ACT_TAX,
                            s.action == ACT_ASSASSINATE,
                            s.action == ACT_STEAL,
                            s.action == ACT_EXCHANGE,
                        ),
                        s.lose_player != s.actor,
                    ),
                    True,
                ),
                If(
                    s.cont == CONT_BLOCK_OK,
                    And(is_blockable(s.action), s.lose_player != s.blocker),
                    True,
                ),
                If(
                    s.cont == CONT_AFTER_FAILED_BLOCK,
                    And(is_blockable(s.action), s.lose_player == s.blocker),
                    True,
                ),
                If(s.assassinate_paid == 1, s.action == ACT_ASSASSINATE, True),
                If(
                    And(
                        s.action == ACT_ASSASSINATE,
                        Or(
                            s.cont == CONT_OPEN_BLOCK,
                            s.cont == CONT_RESOLVE,
                            s.cont == CONT_AFTER_FAILED_BLOCK,
                            s.cont == CONT_BLOCK_OK,
                        ),
                    ),
                    s.assassinate_paid == 1,
                    True,
                ),
            ),
            True,
        )
    )
    clauses.append(
        If(
            s.phase == PH_EXCHANGE,
            And(s.action == ACT_EXCHANGE, s.drawn == 2, s.deck == CARD_COUNT - STARTING_INFLUENCE * n - 2),
            s.deck == CARD_COUNT - STARTING_INFLUENCE * n,
        )
    )
    return And(clauses)


def initial_constraints(s: SymState, start: int = 0) -> BoolRef:
    n = s.n
    clauses: list[BoolRef] = [
        s.bank == DEFAULT_BANK,
        s.phase == PH_ACTION,
        s.actor == start,
        s.turn == 1,
        s.action == ACT_NONE,
        s.target == NONE,
        s.claimed == ROLE_NONE,
        s.claimant == NONE,
        s.challenger == NONE,
        s.source == SRC_ACTION,
        s.blocker == NONE,
        s.lose_player == NONE,
        s.cont == CONT_END,
        s.winner == NONE,
        s.assassinate_paid == 0,
        s.drawn == 0,
        s.deck == CARD_COUNT - STARTING_INFLUENCE * n,
    ]
    paid = 0
    for i in range(n):
        coins = 1 if n == 2 and i == start else 2
        paid += coins
        clauses.extend(
            [
                s.coins[i] == coins,
                s.live[i] == STARTING_INFLUENCE,
                s.revealed[i] == 0,
                s.pending[i] == 0,
            ]
        )
    clauses.append(s.treasury == DEFAULT_BANK - paid)
    return And(clauses)


def cmd_domain(s: SymState, c: SymCmd) -> BoolRef:
    return And(
        c.player >= 0,
        c.player < s.n,
        c.kind >= 0,
        c.kind < CMD_COUNT,
        Or(c.target == NONE, And(c.target >= 0, c.target < s.n)),
        Or(c.role == ROLE_NONE, And(c.role >= ROLE_DUKE, c.role <= ROLE_CONTESSA)),
        Or(c.index == NONE, And(c.index >= 0, c.index <= 1)),
    )


def is_action_cmd(kind: ArithRef) -> BoolRef:
    return And(kind >= CMD_INCOME, kind <= CMD_EXCHANGE)


def action_of_cmd(kind: ArithRef) -> ArithRef:
    return kind  # action commands share numbering with actions


def needs_target(kind: ArithRef) -> BoolRef:
    return Or(kind == CMD_COUP, kind == CMD_ASSASSINATE, kind == CMD_STEAL)


def legal(s: SymState, c: SymCmd, guards: Guards = DEFAULT_GUARDS) -> BoolRef:
    """Legal-move predicate matching apply() + legalMoves()."""
    n = s.n
    player_live = select(s.live, c.player)
    actor_coins = select(s.coins, s.actor)
    target_live = select(s.live, c.target)
    pending_player = select(s.pending, c.player)

    clauses: list[BoolRef] = [
        cmd_domain(s, c),
        s.phase != PH_OVER,
    ]
    if guards.living_only:
        clauses.append(player_live > 0)

    # Action commands
    action_ok: list[BoolRef] = [
        s.phase == PH_ACTION,
        c.player == s.actor,
        is_action_cmd(c.kind),
    ]
    if guards.must_coup:
        action_ok.append(If(actor_coins >= MUST_COUP_COINS, c.kind == CMD_COUP, True))
    if guards.coup_cost:
        action_ok.append(If(c.kind == CMD_COUP, actor_coins >= COUP_COST, True))
    if guards.assassinate_cost:
        action_ok.append(If(c.kind == CMD_ASSASSINATE, actor_coins >= ASSASSINATE_COST, True))
    if guards.no_self_target:
        action_ok.append(If(needs_target(c.kind), c.target != c.player, True))
    action_ok.append(
        If(
            needs_target(c.kind),
            And(c.target >= 0, c.target < n, target_live > 0),
            True,
        )
    )
    action_legal = And(action_ok)

    # Pass
    pass_challenge = And(
        s.phase == PH_ACTION_CHALLENGE,
        pending_player == 1 if guards.require_pending else True,
        If(guards.no_self_challenge, c.player != s.actor, True),
    )
    pass_block = And(
        s.phase == PH_BLOCK,
        pending_player == 1 if guards.require_pending else True,
    )
    pass_block_challenge = And(
        s.phase == PH_BLOCK_CHALLENGE,
        pending_player == 1 if guards.require_pending else True,
        If(guards.no_self_challenge, c.player != s.blocker, True),
    )
    pass_legal = And(c.kind == CMD_PASS, Or(pass_challenge, pass_block, pass_block_challenge))

    # Challenge
    chal_action = And(
        s.phase == PH_ACTION_CHALLENGE,
        pending_player == 1 if guards.require_pending else True,
        If(guards.no_self_challenge, c.player != s.actor, True),
    )
    chal_block = And(
        s.phase == PH_BLOCK_CHALLENGE,
        pending_player == 1 if guards.require_pending else True,
        If(guards.no_self_challenge, c.player != s.blocker, True),
    )
    challenge_legal = And(c.kind == CMD_CHALLENGE, Or(chal_action, chal_block))

    # Block
    block_ok: list[BoolRef] = [
        c.kind == CMD_BLOCK,
        s.phase == PH_BLOCK,
        legal_block_role(s.action, c.role),
    ]
    if guards.block_eligibility:
        block_ok.append(pending_player == 1)
        block_ok.append(If(s.action == ACT_FOREIGN_AID, c.player != s.actor, True))
        block_ok.append(
            If(Or(s.action == ACT_STEAL, s.action == ACT_ASSASSINATE), c.player == s.target, True)
        )
    block_legal = And(block_ok)

    prove_legal = And(
        c.kind == CMD_PROVE,
        s.phase == PH_PROVE,
        c.player == s.claimant,
        # Index is abstracted: a living claimant may attempt prove.
        player_live > 0,
    )
    concede_legal = And(c.kind == CMD_CONCEDE, s.phase == PH_PROVE, c.player == s.claimant)
    reveal_legal = And(
        c.kind == CMD_REVEAL,
        s.phase == PH_LOSE,
        c.player == s.lose_player,
        player_live > 0,
    )
    return_legal = And(c.kind == CMD_RETURN, s.phase == PH_EXCHANGE, c.player == s.actor)

    clauses.append(
        Or(
            action_legal,
            pass_legal,
            challenge_legal,
            block_legal,
            prove_legal,
            concede_legal,
            reveal_legal,
            return_legal,
        )
    )
    return And(clauses)


def _copy_unchanged_meta(s: SymState) -> dict[str, ArithRef]:
    return {
        "bank": s.bank,
        "turn": s.turn,
    }


def state_equalities(dst: SymState, values: dict[str, object]) -> list[BoolRef]:
    eqs: list[BoolRef] = []
    named = dst.named()
    for key, expr in values.items():
        eqs.append(named[key] == expr)
    return eqs


def _base_values(s: SymState) -> dict[str, object]:
    values: dict[str, object] = {
        "treasury": s.treasury,
        "bank": s.bank,
        "deck": s.deck,
        "drawn": s.drawn,
        "phase": s.phase,
        "actor": s.actor,
        "turn": s.turn,
        "action": s.action,
        "target": s.target,
        "claimed": s.claimed,
        "claimant": s.claimant,
        "challenger": s.challenger,
        "source": s.source,
        "blocker": s.blocker,
        "lose_player": s.lose_player,
        "cont": s.cont,
        "winner": s.winner,
        "assassinate_paid": s.assassinate_paid,
    }
    for i in range(s.n):
        values[f"coins_{i}"] = s.coins[i]
        values[f"live_{i}"] = s.live[i]
        values[f"revealed_{i}"] = s.revealed[i]
        values[f"pending_{i}"] = s.pending[i]
    return values


def _clear_window(values: dict[str, object], n: int) -> None:
    values["action"] = IntVal(ACT_NONE)
    values["target"] = IntVal(NONE)
    values["claimed"] = IntVal(ROLE_NONE)
    values["claimant"] = IntVal(NONE)
    values["challenger"] = IntVal(NONE)
    values["blocker"] = IntVal(NONE)
    values["lose_player"] = IntVal(NONE)
    values["cont"] = IntVal(CONT_END)
    values["assassinate_paid"] = IntVal(0)
    values["drawn"] = IntVal(0)
    for i in range(n):
        values[f"pending_{i}"] = IntVal(0)


def _apply_end_turn(s: SymState, values: dict[str, object], live_after: list[ArithRef]) -> None:
    living_after = Sum([If(live_after[i] > 0, 1, 0) for i in range(s.n)])
    winner_idx: ArithRef = IntVal(0)
    for i in range(s.n):
        winner_idx = If(live_after[i] > 0, IntVal(i), winner_idx)
    # next living from current actor, using live_after
    nxt: ArithRef = s.actor
    for step in range(s.n, 0, -1):
        idx_expr = (s.actor + step) % s.n
        live_idx = live_after[0]
        for i in range(1, s.n):
            live_idx = If(idx_expr == i, live_after[i], live_idx)
        nxt = If(live_idx > 0, idx_expr, nxt)

    _clear_window(values, s.n)
    values["phase"] = If(living_after == 1, IntVal(PH_OVER), IntVal(PH_ACTION))
    values["winner"] = If(living_after == 1, winner_idx, IntVal(NONE))
    values["actor"] = If(living_after == 1, s.actor, nxt)
    values["turn"] = If(living_after == 1, s.turn, s.turn + 1)
    values["deck"] = IntVal(CARD_COUNT - STARTING_INFLUENCE * s.n)
    values["drawn"] = IntVal(0)


def _lose_one(
    live: list[ArithRef],
    revealed: list[ArithRef],
    coins: list[ArithRef],
    treasury: ArithRef,
    player: ArithRef,
    n: int,
) -> tuple[list[ArithRef], list[ArithRef], list[ArithRef], ArithRef]:
    live2: list[ArithRef] = []
    rev2: list[ArithRef] = []
    coins2: list[ArithRef] = []
    returned = IntVal(0)
    for i in range(n):
        is_p = player == i
        new_live = If(is_p, live[i] - 1, live[i])
        new_rev = If(is_p, revealed[i] + 1, revealed[i])
        # Return coins when this loss eliminates the player.
        elim = And(is_p, live[i] - 1 == 0)
        new_coins = If(elim, IntVal(0), coins[i])
        returned = If(elim, coins[i], returned)
        live2.append(new_live)
        rev2.append(new_rev)
        coins2.append(new_coins)
    treasury2 = treasury + returned
    return live2, rev2, coins2, treasury2


def transition_constraints(
    s: SymState,
    t: SymState,
    c: SymCmd,
    guards: Guards = DEFAULT_GUARDS,
) -> BoolRef:
    """Relational encoding of one legal engine step.

    The caller must also assert legal(s, c). Each command kind contributes a
    guarded conjunction that writes the successor state t.
    """
    branches: list[BoolRef] = []
    for kind in range(CMD_COUNT):
        branches.append(And(c.kind == kind, _transition_kind(s, t, c, kind, guards)))
    # Game over is stutter-closed so BMC can pad to a fixed horizon.
    stutter = And(s.phase == PH_OVER, _state_equal(s, t))
    return Or(stutter, And(s.phase != PH_OVER, Or(branches)))


def _state_equal(s: SymState, t: SymState) -> BoolRef:
    eqs = []
    sn, tn = s.named(), t.named()
    for key in sn:
        eqs.append(sn[key] == tn[key])
    return And(eqs)


def _write(t: SymState, values: dict[str, object]) -> BoolRef:
    return And(state_equalities(t, values))


def _set_pending_other_living(values: dict[str, object], s: SymState, except_p: ArithRef, live: list[ArithRef] | None = None) -> ArithRef:
    lives = live if live is not None else s.live
    count_terms = []
    for i in range(s.n):
        bit = If(And(lives[i] > 0, except_p != i), IntVal(1), IntVal(0))
        values[f"pending_{i}"] = bit
        count_terms.append(bit)
    return Sum(count_terms)


def _set_pending_block(values: dict[str, object], s: SymState, action: ArithRef, actor: ArithRef, target: ArithRef, live: list[ArithRef]) -> ArithRef:
    count_terms = []
    for i in range(s.n):
        fa = And(action == ACT_FOREIGN_AID, live[i] > 0, actor != i)
        targeted = And(Or(action == ACT_STEAL, action == ACT_ASSASSINATE), target == i, live[i] > 0)
        bit = If(Or(fa, targeted), IntVal(1), IntVal(0))
        values[f"pending_{i}"] = bit
        count_terms.append(bit)
    return Sum(count_terms)


def _open_challenge_or_continue(
    s: SymState,
    values: dict[str, object],
    actor: ArithRef,
    action: ArithRef,
    target: ArithRef,
    live: list[ArithRef],
    coins: list[ArithRef],
    treasury: ArithRef,
    revealed: list[ArithRef],
    assassinate_paid: ArithRef,
    guards: Guards,
) -> BoolRef:
    """Returns constraints that finish the successor after a surviving claim window opener."""
    claimed = claimed_role_for_action(action)
    # Count other living
    others = Sum([If(And(live[i] > 0, actor != i), 1, 0) for i in range(s.n)])
    # We'll encode the three-way split with Ifs on the written fields by
    # building two candidate value maps and selecting. Because values are
    # Python dicts of Z3 exprs, we can write If-selected fields directly.

    # Path A: no claim -> open block or resolve
    # Path B: claim and others>0 -> awaitActionChallenge
    # Path C: claim and others==0 -> open block or resolve
    no_claim = claimed == ROLE_NONE
    open_window = And(claimed != ROLE_NONE, others > 0)

    # First, compute block/resolve successor fields independently by mutating a copy
    # through Ifs after we know whether we open a challenge window.

    # Challenge window fields
    chal_values = dict(values)
    chal_values["phase"] = IntVal(PH_ACTION_CHALLENGE)
    chal_values["actor"] = actor
    chal_values["action"] = action
    chal_values["target"] = target
    chal_values["claimed"] = claimed
    chal_values["claimant"] = actor
    chal_values["challenger"] = IntVal(NONE)
    chal_values["source"] = IntVal(SRC_ACTION)
    chal_values["blocker"] = IntVal(NONE)
    chal_values["assassinate_paid"] = assassinate_paid
    chal_values["treasury"] = treasury
    chal_values["drawn"] = IntVal(0)
    chal_values["deck"] = IntVal(CARD_COUNT - STARTING_INFLUENCE * s.n)
    for i in range(s.n):
        chal_values[f"coins_{i}"] = coins[i]
        chal_values[f"live_{i}"] = live[i]
        chal_values[f"revealed_{i}"] = revealed[i]
        chal_values[f"pending_{i}"] = If(And(live[i] > 0, actor != i), IntVal(1), IntVal(0))

    # Continue: open block or resolve
    cont_values = dict(values)
    _fill_block_or_resolve(
        s,
        cont_values,
        actor,
        action,
        target,
        live,
        coins,
        treasury,
        revealed,
        assassinate_paid,
        guards,
    )

    # Select fields
    for key in list(chal_values.keys()):
        if key in ("bank", "turn"):
            continue
        values[key] = If(open_window, chal_values[key], cont_values[key])
    values["turn"] = s.turn
    values["bank"] = s.bank
    return And(True)


def _fill_block_or_resolve(
    s: SymState,
    values: dict[str, object],
    actor: ArithRef,
    action: ArithRef,
    target: ArithRef,
    live: list[ArithRef],
    coins: list[ArithRef],
    treasury: ArithRef,
    revealed: list[ArithRef],
    assassinate_paid: ArithRef,
    guards: Guards,
) -> None:
    living_now = Sum([If(live[i] > 0, 1, 0) for i in range(s.n)])
    # If someone already won, game over.
    # Else if blockable and eligible pending, awaitBlock; else resolve.

    block_pending_count_terms = []
    pending_bits = []
    for i in range(s.n):
        fa = And(action == ACT_FOREIGN_AID, live[i] > 0, actor != i)
        targeted = And(Or(action == ACT_STEAL, action == ACT_ASSASSINATE), target == i, live[i] > 0)
        bit = If(Or(fa, targeted), IntVal(1), IntVal(0))
        pending_bits.append(bit)
        block_pending_count_terms.append(bit)
    n_blockers = Sum(block_pending_count_terms)
    opens_block = And(is_blockable(action), n_blockers > 0, living_now >= 2)

    block_values = dict(values)
    block_values["phase"] = IntVal(PH_BLOCK)
    block_values["actor"] = actor
    block_values["action"] = action
    block_values["target"] = target
    block_values["claimed"] = IntVal(ROLE_NONE)
    block_values["blocker"] = IntVal(NONE)
    block_values["assassinate_paid"] = assassinate_paid
    block_values["treasury"] = treasury
    block_values["winner"] = IntVal(NONE)
    block_values["drawn"] = IntVal(0)
    block_values["deck"] = IntVal(CARD_COUNT - STARTING_INFLUENCE * s.n)
    for i in range(s.n):
        block_values[f"coins_{i}"] = coins[i]
        block_values[f"live_{i}"] = live[i]
        block_values[f"revealed_{i}"] = revealed[i]
        block_values[f"pending_{i}"] = pending_bits[i]

    resolve_values = dict(values)
    _fill_resolve(
        s,
        resolve_values,
        actor,
        action,
        target,
        live,
        coins,
        treasury,
        revealed,
        assassinate_paid,
        guards,
    )

    # Game-over short circuit if living_now == 1
    over_values = dict(values)
    _apply_end_turn_from_live(s, over_values, live, coins, revealed, treasury)

    for key in list(block_values.keys()):
        chosen = If(living_now == 1, over_values.get(key, values.get(key)), If(opens_block, block_values[key], resolve_values[key]))
        values[key] = chosen


def _apply_end_turn_from_live(
    s: SymState,
    values: dict[str, object],
    live: list[ArithRef],
    coins: list[ArithRef],
    revealed: list[ArithRef],
    treasury: ArithRef,
) -> None:
    tmp = dict(values)
    for i in range(s.n):
        tmp[f"live_{i}"] = live[i]
        tmp[f"coins_{i}"] = coins[i]
        tmp[f"revealed_{i}"] = revealed[i]
    tmp["treasury"] = treasury
    _apply_end_turn(s, tmp, live)
    values.update(tmp)


def _fill_resolve(
    s: SymState,
    values: dict[str, object],
    actor: ArithRef,
    action: ArithRef,
    target: ArithRef,
    live: list[ArithRef],
    coins: list[ArithRef],
    treasury: ArithRef,
    revealed: list[ArithRef],
    assassinate_paid: ArithRef,
    guards: Guards,
) -> None:
    n = s.n
    actor_live = select_list(live, actor, n)
    # Income / Foreign Aid / Tax
    take_income = zmin(IntVal(INCOME_AMOUNT), treasury)
    take_fa = zmin(IntVal(FOREIGN_AID_AMOUNT), treasury)
    take_tax = zmin(IntVal(TAX_AMOUNT), treasury)

    def after_take(amount: ArithRef) -> tuple[list[ArithRef], ArithRef]:
        coins2 = [If(actor == i, coins[i] + amount, coins[i]) for i in range(n)]
        return coins2, treasury - amount

    income_coins, income_treas = after_take(take_income)
    fa_coins, fa_treas = after_take(take_fa)
    tax_coins, tax_treas = after_take(take_tax)

    # Steal
    target_coins = select_list(coins, target, n)
    steal_amt = zmin(IntVal(STEAL_AMOUNT), target_coins) if guards.steal_exact else IntVal(STEAL_AMOUNT)
    steal_coins = []
    for i in range(n):
        steal_coins.append(
            If(actor == i, coins[i] + steal_amt, If(target == i, coins[i] - steal_amt, coins[i]))
        )

    # Exchange
    can_exchange = s.deck >= 2  # deck size is constant outside exchange; use standard size
    std_deck = CARD_COUNT - STARTING_INFLUENCE * n

    # Coup / Assassinate: lose influence on target if alive
    target_live = select_list(live, target, n)
    lose_live, lose_rev, lose_coins, lose_treas = _lose_one(live, revealed, coins, treasury, target, n)
    # If target already dead, no change
    coup_live = [If(target_live > 0, lose_live[i], live[i]) for i in range(n)]
    coup_rev = [If(target_live > 0, lose_rev[i], revealed[i]) for i in range(n)]
    coup_coins = [If(target_live > 0, lose_coins[i], coins[i]) for i in range(n)]
    coup_treas = If(target_live > 0, lose_treas, treasury)
    # After a 2-influence hit, engine asks the target to choose which card to reveal.
    needs_choice = And(target_live == 2)

    # Build per-action successor maps, then select.
    def finish_simple(coins_n: list[ArithRef], treas_n: ArithRef, live_n: list[ArithRef], rev_n: list[ArithRef]) -> dict[str, object]:
        vals = dict(values)
        for i in range(n):
            vals[f"coins_{i}"] = coins_n[i]
            vals[f"live_{i}"] = live_n[i]
            vals[f"revealed_{i}"] = rev_n[i]
        vals["treasury"] = treas_n
        _apply_end_turn(s, vals, live_n)
        # restore coins/live/revealed/treasury after end-turn meta
        for i in range(n):
            vals[f"coins_{i}"] = coins_n[i]
            vals[f"live_{i}"] = live_n[i]
            vals[f"revealed_{i}"] = rev_n[i]
        vals["treasury"] = treas_n
        return vals

    income_vals = finish_simple(income_coins, income_treas, live, revealed)
    fa_vals = finish_simple(fa_coins, fa_treas, live, revealed)
    tax_vals = finish_simple(tax_coins, tax_treas, live, revealed)
    steal_vals = finish_simple(steal_coins, treasury, live, revealed)

    # Coup/assassinate auto-resolve when target has 0 or 1 influence
    auto_vals = finish_simple(coup_coins, coup_treas, coup_live, coup_rev)

    choice_vals = dict(values)
    for i in range(n):
        choice_vals[f"coins_{i}"] = coins[i]
        choice_vals[f"live_{i}"] = live[i]
        choice_vals[f"revealed_{i}"] = revealed[i]
        choice_vals[f"pending_{i}"] = IntVal(0)
    choice_vals["treasury"] = treasury
    choice_vals["phase"] = IntVal(PH_LOSE)
    choice_vals["actor"] = actor
    choice_vals["action"] = action
    choice_vals["target"] = target
    choice_vals["lose_player"] = target
    choice_vals["cont"] = IntVal(CONT_END)
    choice_vals["assassinate_paid"] = IntVal(0)
    choice_vals["winner"] = IntVal(NONE)
    choice_vals["drawn"] = IntVal(0)
    choice_vals["deck"] = IntVal(std_deck)
    choice_vals["turn"] = s.turn

    attack_vals = {}
    for key in auto_vals:
        attack_vals[key] = If(needs_choice, choice_vals.get(key, auto_vals[key]), auto_vals[key])

    exch_vals = dict(values)
    for i in range(n):
        exch_vals[f"coins_{i}"] = coins[i]
        exch_vals[f"live_{i}"] = live[i]
        exch_vals[f"revealed_{i}"] = revealed[i]
        exch_vals[f"pending_{i}"] = IntVal(0)
    exch_vals["treasury"] = treasury
    exch_vals["phase"] = If(can_exchange, IntVal(PH_EXCHANGE), IntVal(PH_ACTION))
    # If deck < 2, engine ends the turn with no draw.
    if_end = dict(exch_vals)
    _apply_end_turn(s, if_end, live)
    for i in range(n):
        if_end[f"coins_{i}"] = coins[i]
        if_end[f"live_{i}"] = live[i]
        if_end[f"revealed_{i}"] = revealed[i]
    if_end["treasury"] = treasury

    exch_vals["phase"] = IntVal(PH_EXCHANGE)
    exch_vals["actor"] = actor
    exch_vals["action"] = IntVal(ACT_EXCHANGE)
    exch_vals["drawn"] = IntVal(2)
    exch_vals["deck"] = IntVal(std_deck - 2)
    exch_vals["assassinate_paid"] = IntVal(0)
    exch_vals["winner"] = IntVal(NONE)
    exch_vals["turn"] = s.turn
    for key in list(exch_vals.keys()):
        exch_vals[key] = If(can_exchange, exch_vals[key], if_end.get(key, exch_vals[key]))

    # Select by action
    keys = set(income_vals) | set(fa_vals) | set(tax_vals) | set(steal_vals) | set(attack_vals) | set(exch_vals)
    for key in keys:
        expr = income_vals.get(key, values.get(key))
        expr = If(action == ACT_FOREIGN_AID, fa_vals.get(key, expr), expr)
        expr = If(action == ACT_TAX, tax_vals.get(key, expr), expr)
        expr = If(action == ACT_STEAL, steal_vals.get(key, expr), expr)
        expr = If(Or(action == ACT_COUP, action == ACT_ASSASSINATE), attack_vals.get(key, expr), expr)
        expr = If(action == ACT_EXCHANGE, exch_vals.get(key, expr), expr)
        values[key] = expr
    # If the actor died before resolution, the engine ends the turn.
    dead_actor_vals = finish_simple(coins, treasury, live, revealed)
    for key in list(values.keys()):
        values[key] = If(actor_live == 0, dead_actor_vals.get(key, values[key]), values[key])
    # assassinate fee stays spent on resolve
    values["assassinate_paid"] = If(values["phase"] == PH_ACTION, IntVal(0), values.get("assassinate_paid", IntVal(0)))


def select_list(arr: Sequence[ArithRef], idx: ArithRef, n: int) -> ArithRef:
    expr: ArithRef = arr[0]
    for i in range(1, n):
        expr = If(idx == i, arr[i], expr)
    return expr


def _transition_kind(
    s: SymState,
    t: SymState,
    c: SymCmd,
    kind: int,
    guards: Guards,
) -> BoolRef:
    values = _base_values(s)
    n = s.n

    if kind in ACTION_COMMANDS:
        action = IntVal(kind)
        actor = c.player
        target = c.target if kind in (CMD_COUP, CMD_ASSASSINATE, CMD_STEAL) else IntVal(NONE)
        coins = list(s.coins)
        treasury = s.treasury
        paid = IntVal(0)
        if kind == CMD_COUP and guards.pay_coup:
            coins = [If(actor == i, s.coins[i] - COUP_COST, s.coins[i]) for i in range(n)]
            treasury = s.treasury + COUP_COST
        if kind == CMD_ASSASSINATE and guards.pay_assassinate:
            coins = [If(actor == i, s.coins[i] - ASSASSINATE_COST, s.coins[i]) for i in range(n)]
            treasury = s.treasury + ASSASSINATE_COST
            paid = IntVal(1)

        if kind in (CMD_INCOME, CMD_COUP):
            # Unchallengeable, unblockable: resolve immediately (coup after paying).
            _fill_resolve(
                s,
                values,
                actor,
                action,
                target,
                s.live,
                coins,
                treasury,
                s.revealed,
                paid,
                guards,
            )
        elif kind == CMD_FOREIGN_AID:
            _fill_block_or_resolve(
                s,
                values,
                actor,
                action,
                target,
                s.live,
                coins,
                treasury,
                s.revealed,
                paid,
                guards,
            )
        else:
            _open_challenge_or_continue(
                s,
                values,
                actor,
                action,
                target,
                s.live,
                coins,
                treasury,
                s.revealed,
                paid,
                guards,
            )
        values["turn"] = If(values["phase"] == PH_ACTION, values["turn"], s.turn)
        return _write(t, values)

    if kind == CMD_PASS:
        # Remove player from pending; if none remain, advance the window.
        remaining = []
        for i in range(n):
            bit = If(c.player == i, IntVal(0), s.pending[i])
            values[f"pending_{i}"] = bit
            remaining.append(bit)
        left = Sum(remaining)

        stay = dict(values)
        stay["phase"] = s.phase

        after_action_chal = dict(values)
        _fill_block_or_resolve(
            s,
            after_action_chal,
            s.actor,
            s.action,
            s.target,
            s.live,
            s.coins,
            s.treasury,
            s.revealed,
            s.assassinate_paid,
            guards,
        )

        after_block_pass = dict(values)
        _fill_resolve(
            s,
            after_block_pass,
            s.actor,
            s.action,
            s.target,
            s.live,
            s.coins,
            s.treasury,
            s.revealed,
            s.assassinate_paid,
            guards,
        )

        after_block_chal_pass = dict(values)
        # Successful unchallenged block: action cancelled, assassinate fee stays spent.
        for i in range(n):
            after_block_chal_pass[f"coins_{i}"] = s.coins[i]
            after_block_chal_pass[f"live_{i}"] = s.live[i]
            after_block_chal_pass[f"revealed_{i}"] = s.revealed[i]
        after_block_chal_pass["treasury"] = s.treasury
        _apply_end_turn(s, after_block_chal_pass, s.live)
        for i in range(n):
            after_block_chal_pass[f"coins_{i}"] = s.coins[i]
            after_block_chal_pass[f"live_{i}"] = s.live[i]
            after_block_chal_pass[f"revealed_{i}"] = s.revealed[i]
        after_block_chal_pass["treasury"] = s.treasury

        advanced = dict(values)
        for key in list(values.keys()):
            expr = stay.get(key, values[key])
            expr = If(s.phase == PH_ACTION_CHALLENGE, after_action_chal.get(key, expr), expr)
            expr = If(s.phase == PH_BLOCK, after_block_pass.get(key, expr), expr)
            expr = If(s.phase == PH_BLOCK_CHALLENGE, after_block_chal_pass.get(key, expr), expr)
            advanced[key] = expr

        for key in list(values.keys()):
            values[key] = If(left > 0, stay.get(key, values[key]), advanced.get(key, values[key]))
        return _write(t, values)

    if kind == CMD_CHALLENGE:
        values["phase"] = IntVal(PH_PROVE)
        values["challenger"] = c.player
        values["claimant"] = If(s.phase == PH_ACTION_CHALLENGE, s.actor, s.blocker)
        values["source"] = If(s.phase == PH_ACTION_CHALLENGE, IntVal(SRC_ACTION), IntVal(SRC_BLOCK))
        values["claimed"] = If(s.phase == PH_ACTION_CHALLENGE, claimed_role_for_action(s.action), s.claimed)
        for i in range(n):
            values[f"pending_{i}"] = IntVal(0)
        return _write(t, values)

    if kind == CMD_BLOCK:
        values["blocker"] = c.player
        values["claimed"] = c.role
        others = _set_pending_other_living(values, s, c.player)
        # If nobody can challenge, the block succeeds immediately.
        success = dict(values)
        _apply_end_turn(s, success, s.live)
        for i in range(n):
            success[f"coins_{i}"] = s.coins[i]
            success[f"live_{i}"] = s.live[i]
            success[f"revealed_{i}"] = s.revealed[i]
        success["treasury"] = s.treasury

        window = dict(values)
        window["phase"] = IntVal(PH_BLOCK_CHALLENGE)
        window["actor"] = s.actor
        window["action"] = s.action
        window["target"] = s.target
        window["blocker"] = c.player
        window["claimed"] = c.role
        window["assassinate_paid"] = s.assassinate_paid
        for key in list(values.keys()):
            values[key] = If(others == 0, success.get(key, values[key]), window.get(key, values[key]))
        return _write(t, values)

    if kind == CMD_PROVE:
        # Abstract roles: prove always succeeds in the over-approximation used
        # for safety. Differential tests exercise the real prove/concede split.
        # Challenger loses 1 influence, then the claim stands.
        live2, rev2, coins2, treas2 = _lose_one(
            s.live, s.revealed, s.coins, s.treasury, s.challenger, n
        )
        challenger_live = select(s.live, s.challenger)
        needs_choice = challenger_live == 2
        cont = If(s.source == SRC_ACTION, IntVal(CONT_OPEN_BLOCK), IntVal(CONT_BLOCK_OK))

        choice = dict(values)
        for i in range(n):
            choice[f"coins_{i}"] = s.coins[i]
            choice[f"live_{i}"] = s.live[i]
            choice[f"revealed_{i}"] = s.revealed[i]
            choice[f"pending_{i}"] = IntVal(0)
        choice["phase"] = IntVal(PH_LOSE)
        choice["lose_player"] = s.challenger
        choice["cont"] = cont
        choice["treasury"] = s.treasury

        auto = dict(values)
        _continue_after_loss(
            s,
            auto,
            live2,
            rev2,
            coins2,
            treas2,
            cont,
            guards,
        )
        for key in list(values.keys()):
            values[key] = If(needs_choice, choice.get(key, values[key]), auto.get(key, values[key]))
        return _write(t, values)

    if kind == CMD_CONCEDE:
        # Action claim fails: refund assassinate, claimant loses, turn ends.
        # Block claim fails: claimant loses, then original action resolves.
        refund_coins = list(s.coins)
        refund_treas = s.treasury
        if True:
            do_refund = And(s.source == SRC_ACTION, s.action == ACT_ASSASSINATE, s.assassinate_paid == 1)
            refund_coins = [
                If(And(do_refund, s.actor == i), s.coins[i] + ASSASSINATE_COST, s.coins[i])
                for i in range(n)
            ]
            refund_treas = If(do_refund, s.treasury - ASSASSINATE_COST, s.treasury)

        claimant_live = select(s.live, s.claimant)
        needs_choice = claimant_live == 2
        live2, rev2, coins2, treas2 = _lose_one(
            s.live, s.revealed, refund_coins, refund_treas, s.claimant, n
        )
        cont = If(s.source == SRC_ACTION, IntVal(CONT_END), IntVal(CONT_AFTER_FAILED_BLOCK))

        choice = dict(values)
        for i in range(n):
            choice[f"coins_{i}"] = refund_coins[i]
            choice[f"live_{i}"] = s.live[i]
            choice[f"revealed_{i}"] = s.revealed[i]
            choice[f"pending_{i}"] = IntVal(0)
        choice["treasury"] = refund_treas
        choice["phase"] = IntVal(PH_LOSE)
        choice["lose_player"] = s.claimant
        choice["cont"] = cont
        choice["assassinate_paid"] = If(do_refund, IntVal(0), s.assassinate_paid)

        auto = dict(values)
        _continue_after_loss(s, auto, live2, rev2, coins2, treas2, cont, guards)
        for key in list(values.keys()):
            values[key] = If(needs_choice, choice.get(key, values[key]), auto.get(key, values[key]))
        return _write(t, values)

    if kind == CMD_REVEAL:
        live2, rev2, coins2, treas2 = _lose_one(
            s.live, s.revealed, s.coins, s.treasury, s.lose_player, n
        )
        _continue_after_loss(s, values, live2, rev2, coins2, treas2, s.cont, guards)
        return _write(t, values)

    if kind == CMD_RETURN:
        # Keep the same live count; drawn cards return to the court deck.
        std_deck = CARD_COUNT - STARTING_INFLUENCE * n
        values["deck"] = IntVal(std_deck)
        values["drawn"] = IntVal(0)
        _apply_end_turn(s, values, s.live)
        for i in range(n):
            values[f"coins_{i}"] = s.coins[i]
            values[f"live_{i}"] = s.live[i]
            values[f"revealed_{i}"] = s.revealed[i]
        values["treasury"] = s.treasury
        values["deck"] = If(values["phase"] == PH_OVER, IntVal(std_deck), IntVal(std_deck))
        return _write(t, values)

    return And(False)


def _continue_after_loss(
    s: SymState,
    values: dict[str, object],
    live: list[ArithRef],
    revealed: list[ArithRef],
    coins: list[ArithRef],
    treasury: ArithRef,
    cont: ArithRef,
    guards: Guards,
) -> None:
    n = s.n
    living_after = Sum([If(live[i] > 0, 1, 0) for i in range(n)])

    end_vals = dict(values)
    for i in range(n):
        end_vals[f"live_{i}"] = live[i]
        end_vals[f"revealed_{i}"] = revealed[i]
        end_vals[f"coins_{i}"] = coins[i]
    end_vals["treasury"] = treasury
    _apply_end_turn(s, end_vals, live)
    for i in range(n):
        end_vals[f"live_{i}"] = live[i]
        end_vals[f"revealed_{i}"] = revealed[i]
        end_vals[f"coins_{i}"] = coins[i]
    end_vals["treasury"] = treasury

    open_vals = dict(values)
    _fill_block_or_resolve(
        s,
        open_vals,
        s.actor,
        s.action,
        s.target,
        live,
        coins,
        treasury,
        revealed,
        s.assassinate_paid,
        guards,
    )

    resolve_vals = dict(values)
    _fill_resolve(
        s,
        resolve_vals,
        s.actor,
        s.action,
        s.target,
        live,
        coins,
        treasury,
        revealed,
        s.assassinate_paid,
        guards,
    )

    cancel_vals = dict(values)
    # cancelAction refunds assassinate if still paid, then ends the turn.
    do_refund = And(s.action == ACT_ASSASSINATE, s.assassinate_paid == 1)
    cancel_coins = [
        If(And(do_refund, s.actor == i), coins[i] + ASSASSINATE_COST, coins[i]) for i in range(n)
    ]
    cancel_treas = If(do_refund, treasury - ASSASSINATE_COST, treasury)
    for i in range(n):
        cancel_vals[f"live_{i}"] = live[i]
        cancel_vals[f"revealed_{i}"] = revealed[i]
        cancel_vals[f"coins_{i}"] = cancel_coins[i]
    cancel_vals["treasury"] = cancel_treas
    _apply_end_turn(s, cancel_vals, live)
    for i in range(n):
        cancel_vals[f"live_{i}"] = live[i]
        cancel_vals[f"revealed_{i}"] = revealed[i]
        cancel_vals[f"coins_{i}"] = cancel_coins[i]
    cancel_vals["treasury"] = cancel_treas

    block_ok_vals = dict(end_vals)

    after_failed = dict(resolve_vals)

    for key in list(end_vals.keys()):
        expr = end_vals.get(key, values.get(key))
        expr = If(cont == CONT_OPEN_BLOCK, open_vals.get(key, expr), expr)
        expr = If(cont == CONT_RESOLVE, resolve_vals.get(key, expr), expr)
        expr = If(cont == CONT_CANCEL, cancel_vals.get(key, expr), expr)
        expr = If(cont == CONT_BLOCK_OK, block_ok_vals.get(key, expr), expr)
        expr = If(cont == CONT_AFTER_FAILED_BLOCK, after_failed.get(key, expr), expr)
        expr = If(living_after == 1, end_vals.get(key, expr), expr)
        values[key] = expr


def safety_nonnegative_and_cards(s: SymState) -> BoolRef:
    clauses: list[BoolRef] = [s.treasury >= 0, total_cards(s) <= CARD_COUNT]
    for i in range(s.n):
        clauses.append(s.coins[i] >= 0)
    return And(clauses)


def concrete_int(model, expr: ArithRef) -> int:
    val = model.eval(expr, model_completion=True)
    return val.as_long()


def dump_state(model, s: SymState) -> dict[str, object]:
    data: dict[str, object] = {
        "n": s.n,
        "treasury": concrete_int(model, s.treasury),
        "bank": concrete_int(model, s.bank),
        "deck": concrete_int(model, s.deck),
        "drawn": concrete_int(model, s.drawn),
        "phase": concrete_int(model, s.phase),
        "phaseName": PHASE_NAMES.get(concrete_int(model, s.phase), "?"),
        "actor": concrete_int(model, s.actor),
        "turn": concrete_int(model, s.turn),
        "action": concrete_int(model, s.action),
        "target": concrete_int(model, s.target),
        "claimed": concrete_int(model, s.claimed),
        "claimant": concrete_int(model, s.claimant),
        "challenger": concrete_int(model, s.challenger),
        "blocker": concrete_int(model, s.blocker),
        "winner": concrete_int(model, s.winner),
        "assassinate_paid": concrete_int(model, s.assassinate_paid),
        "players": [],
    }
    players = []
    for i in range(s.n):
        players.append(
            {
                "id": f"P{i}",
                "coins": concrete_int(model, s.coins[i]),
                "live": concrete_int(model, s.live[i]),
                "revealed": concrete_int(model, s.revealed[i]),
                "pending": concrete_int(model, s.pending[i]),
            }
        )
    data["players"] = players
    return data


def dump_cmd(model, c: SymCmd) -> dict[str, object]:
    kind = concrete_int(model, c.kind)
    return {
        "player": concrete_int(model, c.player),
        "kind": kind,
        "kindName": CMD_NAMES.get(kind, "?"),
        "target": concrete_int(model, c.target),
        "role": concrete_int(model, c.role),
        "index": concrete_int(model, c.index),
    }
