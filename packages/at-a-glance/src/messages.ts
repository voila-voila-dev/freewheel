import english from "#messages/en.json" with { type: "json" };
import french from "#messages/fr.json" with { type: "json" };

export type Messages = typeof english;

export const messagesByLanguage = {
	en: english,
	fr: french satisfies Messages,
};

export type Language = keyof typeof messagesByLanguage;

/** A message with its blanks filled: `{name}` by what `words` has under it. */
export const fill = (
	message: string,
	words: Readonly<Record<string, string | number>>,
): string =>
	message.replace(/\{(\w+)\}/g, (blank, name: string) =>
		String(words[name] ?? blank),
	);
