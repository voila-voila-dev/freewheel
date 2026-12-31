import {
	type Messages as GlanceMessages,
	messagesByLanguage as glanceMessages,
	type Language,
} from "@freewheel/at-a-glance/messages";
import { createContext, useContext } from "react";
import english from "#messages/en.json" with { type: "json" };
import french from "#messages/fr.json" with { type: "json" };

export interface Messages {
	readonly language: Language;
	readonly room: typeof english;
	/** The sentences the terminal says too. */
	readonly glance: GlanceMessages;
}

export const messagesByLanguage: Readonly<Record<Language, Messages>> = {
	en: { language: "en", room: english, glance: glanceMessages.en },
	fr: { language: "fr", room: french, glance: glanceMessages.fr },
};

/** The first language of the browser that there is, English otherwise. */
export const messagesFor = (languages: ReadonlyArray<string>): Messages => {
	const spoken = languages.map((language) => language.slice(0, 2));
	const known = spoken.find((language) => language in messagesByLanguage);
	return messagesByLanguage[(known ?? "en") as Language];
};

export const MessagesContext = createContext(messagesByLanguage.en);

export const useMessages = (): Messages => useContext(MessagesContext);
