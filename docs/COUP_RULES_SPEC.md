# Coup rules specification

This document is the rules contract for `@coup/engine`. The engine implements base Coup for 2 to 6 players. Reformation and Inquisitor are out of scope.

Sources: Indie Boards and Cards Coup rules, including the published two-player starting-coin rule and the assassination double-loss note.

## Components

- 15 character cards. Three copies each of Duke, Assassin, Captain, Ambassador, and Contessa.
- Coins. The engine tracks each player's coins and the treasury. The default bank is 50 coins.

## Setup

1. Shuffle the 15 cards.
2. Deal 2 face-down influence cards to each player.
3. Place the remaining cards face-down as the Court deck.
4. In a 3 to 6 player game, each player starts with 2 coins.
5. In a 2 player game, the starting player receives 1 coin and the other player receives 2 coins.
6. Remaining coins form the treasury.
7. The starting player takes the first turn.

Players may look at their own face-down cards. Face-down cards stay hidden from every other player. Coin counts, face-up cards, and the deck size are public.

## Goal

The last player with at least one face-down influence card wins.

## Influence

A player loses influence by turning one face-down card face-up. The player chooses which face-down card to reveal when two remain. A face-up card stays visible and grants no ability.

When a player has no face-down cards, that player is eliminated. Eliminated players return all of their coins to the treasury. They cannot act, challenge, block, prove, or be targeted.

If a player has one face-down card and must lose influence, the engine reveals that card with no extra prompt.

## Turn structure

Play proceeds clockwise. The current living player must take exactly one action. Passing on your turn is illegal.

If the current player has 10 or more coins, the only legal action is Coup.

After a legal action is declared:

1. If the action claims a character, every other living player may challenge that claim.
2. Challenges resolve before blocks and before the action effect.
3. If the action survives the challenge window and can be blocked, eligible players may block.
4. A block is itself a character claim and may be challenged.
5. If the action is still live, its effect resolves.
6. Play advances to the next living player, unless the game has ended.

The first valid challenge or block in a window wins. Later duplicate challenges, blocks, or passes from a player who already responded are rejected.

## Actions

| Action | Cost | Target | Claim | Challenge | Block | Effect |
| --- | --- | --- | --- | --- | --- | --- |
| Income | 0 | none | none | no | no | Take 1 coin from the treasury |
| Foreign Aid | 0 | none | none | no | any other living player may claim Duke | Take 2 coins from the treasury |
| Coup | 7 | one living opponent | none | no | no | Target loses 1 influence |
| Tax | 0 | none | Duke | yes | no | Take 3 coins from the treasury |
| Assassinate | 3 paid on declare | one living opponent | Assassin | yes | target may claim Contessa | Target loses 1 influence |
| Steal | 0 | one living opponent | Captain | yes | target may claim Captain or Ambassador | Take min(2, target coins) |
| Exchange | 0 | none | Ambassador | yes | no | Draw 2, then return 2 |

Income, Foreign Aid, and Coup claim no character.

Assassinate requires at least 3 coins. Coup requires at least 7 coins. Steal may target a player with 0, 1, or 2 or more coins. A steal from 0 coins transfers 0. A steal from 1 coin transfers 1.

If the treasury holds fewer coins than Income, Foreign Aid, or Tax requests, the actor takes the remaining treasury coins.

## Challenges

Any living player other than the claimant may challenge a character claim. The claimant is not required to hold the claimed card.

The challenged player must prove the claim or concede.

- Prove: reveal a face-down card of the claimed role. If the player holds two matching cards, the player chooses which one to reveal. The revealed card returns to the Court deck. The deck is shuffled. The player draws a replacement. The challenger loses 1 influence. The claim stands.
- Concede: the challenged player loses 1 influence. The claim fails. A player may concede even when holding the claimed card.

A player who cannot show the claimed role can only concede.

If an action claim fails, the action is cancelled. Coins paid as the cost of that action return to the actor. Assassinate is the action that pays a cost up front.

If a block claim fails, the block is cancelled and the original action proceeds, unless a later rule ends the turn.

A player may choose not to prove a true claim. That choice is a concede.

## Blocks

| Action | Who may block | Legal block claims |
| --- | --- | --- |
| Foreign Aid | any living player except the actor | Duke |
| Steal | the target, if still alive | Captain or Ambassador |
| Assassinate | the target, if still alive | Contessa |

A successful unchallenged block, or a block whose challenge fails, cancels the action. Coins already paid stay spent.

If every eligible blocker passes, the action resolves.

## Assassination timing

1. The actor pays 3 coins to the treasury and claims Assassin.
2. Other living players may challenge the Assassin claim.
3. If the claim fails, the actor loses 1 influence, the 3 coins return, and the assassination ends.
4. If the claim stands, the target may claim Contessa, if the target is still alive.
5. If the Contessa block stands, the assassination fails and the 3 coins stay spent.
6. If the target does not block, or the Contessa claim fails, the target loses 1 influence.

Double loss cases:

- The target challenges Assassinate and loses. The target loses 1 influence for the failed challenge. If the target still has influence, the assassination continues and can remove a second influence.
- The target bluffs Contessa and loses the challenge. The target loses 1 influence for the failed challenge. If the target still has influence, the assassination removes a second influence.
- If the target has 1 influence and loses that first loss, the target is eliminated. The engine does not prompt for a second reveal.

If the target is eliminated by a failed challenge against Assassinate, the assassination does not apply to a dead player. The 3 coins stay spent because the Assassin claim was not defeated.

## Exchange

After an Exchange claim stands:

1. The actor draws 2 cards from the Court deck.
2. The actor holds those cards plus remaining face-down influences.
3. The actor returns exactly 2 cards to the Court deck.
4. The remaining cards become the actor's face-down influences.

A player with 2 live influences holds 4 cards and keeps 2. A player with 1 live influence holds 3 cards and keeps 1. Card count and the role multiset stay conserved. Drawn cards are visible only to the exchanging player.

## Hidden information

`projectStateForPlayer(state, playerId)` is the only player-facing view.

The projection includes:

- the viewer's own face-down cards
- every player's coin count, face-up cards, and living or eliminated status
- public phase data, including claims, targets, and whose response is pending
- Court deck size

The projection excludes:

- every other player's face-down cards
- Court deck order and contents
- Exchange draws, unless the viewer is the exchanging player

Serialized projection JSON must not contain those hidden card ids.

## State transition matrix

| Current phase | Command | Next phase |
| --- | --- | --- |
| awaitAction | Income | next awaitAction, or gameOver |
| awaitAction | Foreign Aid | awaitBlock for Duke |
| awaitAction | Coup | target awaitLoseInfluence, then next awaitAction or gameOver |
| awaitAction | Tax, Assassinate, Steal, Exchange | awaitActionChallenge |
| awaitActionChallenge | pass, pending remain | awaitActionChallenge |
| awaitActionChallenge | pass, last pending | awaitBlock or resolve |
| awaitActionChallenge | challenge | awaitProve |
| awaitProve | prove | challenger awaitLoseInfluence, then continue |
| awaitProve | concede | claimant awaitLoseInfluence, then cancel or continue per claim source |
| awaitBlock | pass, pending remain | awaitBlock |
| awaitBlock | pass, last pending | resolve action |
| awaitBlock | block | awaitBlockChallenge |
| awaitBlockChallenge | pass, last pending | action cancelled, next awaitAction |
| awaitBlockChallenge | challenge | awaitProve |
| awaitLoseInfluence | reveal | continuation stored on the phase |
| awaitExchange | returnCards | next awaitAction |
| gameOver | any | rejected |

## Engine invariants

After every legal transition the following hold.

- The 15 cards are a partition of live influences, face-up cards, Court deck, and pending Exchange cards.
- The role multiset is exactly 3 of each role.
- Every coin count is a non-negative integer.
- Player coins plus treasury equal the bank total.
- A non-terminal state has at least one legal command.
- A terminal state has exactly one living player, and that player is the winner.

## Out of scope

- Reformation, Inquisitor, and team variants
- The alternate two-player draft setup
- Table talk, timers, and networking
- UI
