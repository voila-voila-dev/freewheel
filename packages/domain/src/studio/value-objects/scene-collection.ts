import { Schema } from "effect";
import { Layer, MediaFile, Volume } from "#studio/value-objects/layer.ts";
import { SceneId } from "#studio/value-objects/scene-id.ts";

/** What viewers see and hear at a given moment. */
export const Scene = Schema.Struct({
	id: SceneId,
	name: Schema.String,
	/** From the back to the front. */
	layers: Schema.Array(Layer),
	/** Played over and over while the scene is on air. */
	music: Schema.NullOr(Schema.Struct({ file: MediaFile, volume: Volume })),
});

export type Scene = typeof Scene.Type;

/**
 * The studio's scene file, field by field. The studio itself (`crates/studio`) has the last word: it
 * also checks how scenes refer to one another.
 */
export const SceneCollection = Schema.Struct({
	version: Schema.Literal(1),
	/** The scene a live begins with. */
	first: SceneId,
	/** Shown by itself while the camera is away. */
	waiting: SceneId,
	/** Shows and plays nothing of the camera. */
	private: SceneId,
	scenes: Schema.Array(Scene),
});

export type SceneCollection = typeof SceneCollection.Type;
