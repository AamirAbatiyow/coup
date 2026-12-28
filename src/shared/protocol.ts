import { z } from "zod";
import { ACTION_KINDS, CHARACTERS } from "./types.ts";

export const NameSchema = z
  .string()
  .trim()
  .min(1)
  .max(24)
  .regex(/^[A-Za-z0-9 _-]+$/);

export const RoomCodeSchema = z
  .string()
  .trim()
  .toUpperCase()
  .regex(/^[A-Z]{4}$/);

export const CreateRoomSchema = z
  .object({
    name: NameSchema,
  })
  .strict();

export const JoinRoomSchema = z
  .object({
    name: NameSchema,
  })
  .strict();

const ActionCommandSchema = z
  .object({
    type: z.literal("action"),
    action: z.enum(ACTION_KINDS),
    targetId: z.string().min(1).max(64).optional(),
    playerId: z.string().min(1).max(64).optional(),
  })
  .strict();

const ChallengeCommandSchema = z
  .object({
    type: z.literal("challenge"),
    playerId: z.string().min(1).max(64).optional(),
  })
  .strict();

const BlockCommandSchema = z
  .object({
    type: z.literal("block"),
    character: z.enum(CHARACTERS),
    playerId: z.string().min(1).max(64).optional(),
  })
  .strict();

const PassCommandSchema = z
  .object({
    type: z.literal("pass"),
    playerId: z.string().min(1).max(64).optional(),
  })
  .strict();

const LoseInfluenceCommandSchema = z
  .object({
    type: z.literal("lose_influence"),
    cardId: z.string().min(1).max(64),
    playerId: z.string().min(1).max(64).optional(),
  })
  .strict();

const ExchangeCommandSchema = z
  .object({
    type: z.literal("exchange"),
    keepIds: z.tuple([z.string().min(1).max(64), z.string().min(1).max(64)]),
    playerId: z.string().min(1).max(64).optional(),
  })
  .strict();

export const GameCommandSchema = z.discriminatedUnion("type", [
  ActionCommandSchema,
  ChallengeCommandSchema,
  BlockCommandSchema,
  PassCommandSchema,
  LoseInfluenceCommandSchema,
  ExchangeCommandSchema,
]);

export const ClientMessageSchema = z.discriminatedUnion("type", [
  z
    .object({
      type: z.literal("hello"),
      sessionToken: z.string().min(16).max(128),
    })
    .strict(),
  z
    .object({
      type: z.literal("command"),
      command: GameCommandSchema,
    })
    .strict(),
  z.object({ type: z.literal("start") }).strict(),
  z.object({ type: z.literal("rematch") }).strict(),
]);

export type ClientMessage = z.infer<typeof ClientMessageSchema>;
export type ParsedGameCommand = z.infer<typeof GameCommandSchema>;

export function parseJson(raw: string): unknown {
  return JSON.parse(raw) as unknown;
}
