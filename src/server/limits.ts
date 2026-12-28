/** Shared server timing, rate-limit, and memory bounds. */

export const DEFAULT_RESPONSE_TIMEOUT_MS = 90_000;
export const DEFAULT_BOT_DELAY_MS = 350;

export const MAX_SEATS = 6;
export const MAX_SPECTATORS = 32;

/** Per-socket token bucket: burst capacity and refill rate. */
export const RATE_BUCKET_CAPACITY = 30;
export const RATE_REFILL_PER_SEC = 15;

/** Client-originated tasks waiting on a room's serialized queue. */
export const MAX_PENDING_CLIENT_TASKS = 64;

/** Extra headroom for timeout, bot, hello, disconnect, and match-clock tasks. */
export const MAX_PENDING_INTERNAL_TASKS = 16;

export const MAX_PENDING_TASKS =
  MAX_PENDING_CLIENT_TASKS + MAX_PENDING_INTERNAL_TASKS;

export const MAX_PROCESSED_COMMANDS = 512;
export const MAX_LOG_LINES = 400;
export const HTTP_BODY_MAX_BYTES = 16_384;

/**
 * Disconnected seats stay reserved. The open window deadline is the reconnect
 * grace: a late hello cannot extend it, and timeout auto-play still fires.
 */
export const RECONNECT_GRACE_FOLLOWS_WINDOW = true;

/**
 * Upper bound on resolved windows in an all-AFK match after the progressing
 * timeout policy. Used as the match-clock multiplier.
 */
export const MAX_AFK_MATCH_WINDOWS = 256;

export const MATCH_CLOCK_WINDOWS = MAX_AFK_MATCH_WINDOWS;
