import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { MessagesContext, messagesFor } from "#/i18n/messages.ts";
import { router } from "#/router.tsx";
import "#/styles.css";

const messages = messagesFor(navigator.languages);
document.documentElement.lang = messages.language;
document.title = `${messages.room.title} · freewheel`;

const root = document.getElementById("root");
if (root) {
	createRoot(root).render(
		<StrictMode>
			<MessagesContext value={messages}>
				<RouterProvider router={router} />
			</MessagesContext>
		</StrictMode>,
	);
}
