import { expect, it } from "bun:test";
import { Schema } from "effect";
import { StudioNews } from "#studio/value-objects/studio-news.ts";

// The studio's own tests say the same (crates/freewheel-studio/tests/control.rs).
it("reads what the studio says", async () => {
	const news: unknown = await Bun.file(
		new URL("../../../fixtures/studio-news.json", import.meta.url),
	).json();
	expect<unknown>(
		Schema.decodeUnknownSync(StudioNews, { onExcessProperty: "error" })(news),
	).toEqual(news);
});
