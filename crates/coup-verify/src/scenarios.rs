//! Starting positions for exhaustive reduced-deck search and adversarial subgraphs.

use crate::model::{counts_from_roles, standard_starting_coins, Game, Role, Setup, ROLE_COUNT};

pub fn reduced_copies() -> [u8; ROLE_COUNT] {
    [2; ROLE_COUNT]
}

pub fn official_copies() -> [u8; ROLE_COUNT] {
    [3; ROLE_COUNT]
}

pub fn reduced_deck_starts(bank: u8) -> Vec<Game> {
    let copies = reduced_copies();
    let mut starts = Vec::new();
    for hand0 in two_card_hands(copies) {
        let mut remain = copies;
        sub_counts(&mut remain, hand0);
        for hand1 in two_card_hands(remain) {
            let mut deck = remain;
            sub_counts(&mut deck, hand1);
            starts.push(opening_two_player(copies, bank, hand0, hand1, deck, 0));
        }
    }
    starts
}

pub fn adversarial_starts() -> Vec<(&'static str, Game)> {
    vec![
        ("assassinate-double-loss", assassinate_double_loss()),
        ("contessa-block", contessa_block()),
        ("ambassador-exchange", ambassador_exchange()),
        ("mandatory-coup-10", mandatory_coup()),
    ]
}

fn opening_two_player(
    copies: [u8; ROLE_COUNT],
    bank: u8,
    hand0: [u8; ROLE_COUNT],
    hand1: [u8; ROLE_COUNT],
    deck: [u8; ROLE_COUNT],
    actor: u8,
) -> Game {
    let c0 = standard_starting_coins(2, actor, 0);
    let c1 = standard_starting_coins(2, actor, 1);
    Game::from_setup(&Setup {
        copies,
        bank,
        treasury: bank - c0 - c1,
        actor,
        players: vec![(c0, hand0, [0; ROLE_COUNT]), (c1, hand1, [0; ROLE_COUNT])],
        deck,
    })
}

fn two_card_hands(available: [u8; ROLE_COUNT]) -> Vec<[u8; ROLE_COUNT]> {
    let mut hands = Vec::new();
    for i in 0..ROLE_COUNT {
        for j in i..ROLE_COUNT {
            if i == j {
                if available[i] >= 2 {
                    let mut hand = [0; ROLE_COUNT];
                    hand[i] = 2;
                    hands.push(hand);
                }
            } else if available[i] >= 1 && available[j] >= 1 {
                let mut hand = [0; ROLE_COUNT];
                hand[i] = 1;
                hand[j] = 1;
                hands.push(hand);
            }
        }
    }
    hands
}

fn sub_counts(into: &mut [u8; ROLE_COUNT], take: [u8; ROLE_COUNT]) {
    for (slot, taken) in into.iter_mut().zip(take.iter()) {
        *slot -= *taken;
    }
}

fn official_game(coins: [u8; 2], hands: [[Role; 2]; 2], deck_roles: &[Role], actor: u8) -> Game {
    let copies = official_copies();
    let live0 = counts_from_roles(&hands[0]);
    let live1 = counts_from_roles(&hands[1]);
    let mut deck = copies;
    sub_counts(&mut deck, live0);
    sub_counts(&mut deck, live1);
    let expected_deck = counts_from_roles(deck_roles);
    assert_eq!(deck, expected_deck, "scenario deck does not conserve cards");
    let bank = coins[0] + coins[1] + 40;
    Game::from_setup(&Setup {
        copies,
        bank,
        treasury: 40,
        actor,
        players: vec![
            (coins[0], live0, [0; ROLE_COUNT]),
            (coins[1], live1, [0; ROLE_COUNT]),
        ],
        deck,
    })
}

fn remaining_roles(hands: [[Role; 2]; 2]) -> Vec<Role> {
    let mut counts = official_copies();
    for hand in hands {
        for role in hand {
            counts[role.idx()] -= 1;
        }
    }
    let mut roles = Vec::new();
    for role in Role::ALL {
        for _ in 0..counts[role.idx()] {
            roles.push(role);
        }
    }
    roles
}

fn assassinate_double_loss() -> Game {
    // Actor claims Assassin. Target has two influence and can challenge, then still be assassinated.
    let hands = [
        [Role::Assassin, Role::Duke],
        [Role::Captain, Role::Ambassador],
    ];
    official_game([5, 2], hands, &remaining_roles(hands), 0)
}

fn contessa_block() -> Game {
    let hands = [
        [Role::Assassin, Role::Duke],
        [Role::Contessa, Role::Captain],
    ];
    official_game([5, 2], hands, &remaining_roles(hands), 0)
}

fn ambassador_exchange() -> Game {
    let hands = [
        [Role::Ambassador, Role::Duke],
        [Role::Contessa, Role::Captain],
    ];
    official_game([2, 2], hands, &remaining_roles(hands), 0)
}

fn mandatory_coup() -> Game {
    let hands = [
        [Role::Duke, Role::Captain],
        [Role::Contessa, Role::Ambassador],
    ];
    official_game([10, 2], hands, &remaining_roles(hands), 0)
}
