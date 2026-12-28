export const ACTION_BY_KEY = {
  1: "Income",
  2: "ForeignAid",
  3: "Coup",
  4: "Tax",
  5: "Assassinate",
  6: "Steal",
  7: "Exchange",
};

export const ACTION_KEY_BY_TYPE = {
  Income: "1",
  ForeignAid: "2",
  Coup: "3",
  Tax: "4",
  Assassinate: "5",
  Steal: "6",
  Exchange: "7",
};

export const TARGET_KEYS = ["q", "w", "e", "r", "t"];
export const TARGETED_ACTIONS = new Set(["Coup", "Assassinate", "Steal"]);

export function livingOpponents(game) {
  return game.players.filter((player) => player.alive && player.id !== game.youId);
}

export function legalActionTypes(game) {
  const types = new Set();
  for (const choice of game.legal) {
    if (choice.type === "DeclareAction") {
      types.add(choice.action.type);
    }
  }
  return types;
}

export function findDeclare(game, actionType, targetId) {
  return game.legal.find((choice) => {
    if (choice.type !== "DeclareAction") return false;
    if (choice.action.type !== actionType) return false;
    if (targetId) return choice.action.targetId === targetId;
    return true;
  });
}

export function findChoice(game, type) {
  return game.legal.find((choice) => choice.type === type) ?? null;
}

export function blockChoices(game) {
  return game.legal.filter((choice) => choice.type === "Block");
}

function targetFromKey(game, key) {
  const index = TARGET_KEYS.indexOf(key);
  if (index < 0) return null;
  return livingOpponents(game)[index] ?? null;
}

/**
 * Resolve a speed-play key into an intent.
 * ui.targeting: action type waiting for a target, or null
 * ui.blockPick: true when Steal block needs Captain vs Ambassador
 */
export function resolvePlayKey(game, rawKey, ui = {}) {
  if (!game) return { kind: "none" };
  const key = String(rawKey).toLowerCase();

  if (key === "escape") {
    return { kind: "cancel" };
  }

  if (game.phase.type === "AwaitingExchangeSelection" && game.phase.playerId === game.youId) {
    if (key === "enter") return { kind: "confirmExchange" };
    if (key >= "1" && key <= "9") {
      return { kind: "toggleExchange", index: Number(key) - 1 };
    }
    return { kind: "none" };
  }

  if (game.phase.type === "AwaitingInfluenceLoss" && game.phase.playerId === game.youId) {
    if (key === "1" || key === "2") {
      const choice = game.legal.find(
        (item) => item.type === "LoseInfluence" && item.cardIndex === Number(key) - 1,
      );
      if (choice) return { kind: "command", choice };
    }
    return { kind: "none" };
  }

  if (ui.blockPick) {
    const blocks = blockChoices(game);
    if (key === "1" && blocks[0]) return { kind: "command", choice: blocks[0] };
    if (key === "2" && blocks[1]) return { kind: "command", choice: blocks[1] };
    if (key === "b" && blocks[0] && blocks.length === 1) {
      return { kind: "command", choice: blocks[0] };
    }
    return { kind: "none" };
  }

  if (ui.targeting) {
    const opponent = targetFromKey(game, key);
    if (opponent) {
      const choice = findDeclare(game, ui.targeting, opponent.id);
      if (choice) return { kind: "command", choice };
    }
    if (key >= "1" && key <= "5") {
      const opponentByNumber = livingOpponents(game)[Number(key) - 1];
      if (opponentByNumber) {
        const choice = findDeclare(game, ui.targeting, opponentByNumber.id);
        if (choice) return { kind: "command", choice };
      }
    }
    return { kind: "none" };
  }

  if (key === "c") {
    const challenge = findChoice(game, "Challenge");
    if (challenge) return { kind: "command", choice: challenge };
  }
  if (key === "p") {
    const pass = findChoice(game, "Pass");
    if (pass) return { kind: "command", choice: pass };
  }
  if (key === "b") {
    const blocks = blockChoices(game);
    if (blocks.length === 1) return { kind: "command", choice: blocks[0] };
    if (blocks.length > 1) return { kind: "blockPick" };
  }

  const actionType = ACTION_BY_KEY[key];
  if (!actionType) return { kind: "none" };
  if (!legalActionTypes(game).has(actionType)) return { kind: "none" };

  if (!TARGETED_ACTIONS.has(actionType)) {
    const choice = findDeclare(game, actionType);
    return choice ? { kind: "command", choice } : { kind: "none" };
  }

  const targets = livingOpponents(game).filter((opponent) =>
    Boolean(findDeclare(game, actionType, opponent.id)),
  );
  if (targets.length === 1) {
    const choice = findDeclare(game, actionType, targets[0].id);
    return choice ? { kind: "command", choice } : { kind: "none" };
  }
  if (targets.length > 1) {
    return { kind: "target", actionType };
  }
  return { kind: "none" };
}
