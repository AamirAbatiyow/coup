import { z } from "zod";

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

const PlayerIdSchema = z.string().min(1).max(64);
const CardIdSchema = z.string().min(1).max(64);
const RoleSchema = z.enum(["duke", "assassin", "captain", "ambassador", "contessa"]);
const InfluenceIndexSchema = z.number().int().min(0).max(3);

export const CommandSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("income") }).strict(),
  z.object({ kind: z.literal("foreignAid") }).strict(),
  z.object({ kind: z.literal("coup"), target: PlayerIdSchema }).strict(),
  z.object({ kind: z.literal("tax") }).strict(),
  z.object({ kind: z.literal("assassinate"), target: PlayerIdSchema }).strict(),
  z.object({ kind: z.literal("steal"), target: PlayerIdSchema }).strict(),
  z.object({ kind: z.literal("exchange") }).strict(),
  z.object({ kind: z.literal("challenge") }).strict(),
  z.object({ kind: z.literal("pass") }).strict(),
  z.object({ kind: z.literal("block"), role: RoleSchema }).strict(),
  z.object({ kind: z.literal("prove"), influenceIndex: InfluenceIndexSchema }).strict(),
  z.object({ kind: z.literal("concede") }).strict(),
  z.object({ kind: z.literal("reveal"), influenceIndex: InfluenceIndexSchema }).strict(),
  z
    .object({
      kind: z.literal("returnCards"),
      cardIds: z.tuple([CardIdSchema, CardIdSchema]),
    })
    .strict(),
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
      commandId: z.string().min(8).max(80),
      command: CommandSchema,
      playerId: PlayerIdSchema.optional(),
      turnId: z.number().int().nonnegative().optional(),
      windowId: z.number().int().nonnegative().optional(),
    })
    .strict(),
  z.object({ type: z.literal("start") }).strict(),
  z.object({ type: z.literal("rematch") }).strict(),
  z.object({ type: z.literal("addBot") }).strict(),
  z
    .object({
      type: z.literal("removeBot"),
      botId: PlayerIdSchema,
    })
    .strict(),
]);

export type ClientMessage = z.infer<typeof ClientMessageSchema>;
export type ParsedCommand = z.infer<typeof CommandSchema>;

export function parseJson(raw: string): unknown {
  return JSON.parse(raw) as unknown;
}
