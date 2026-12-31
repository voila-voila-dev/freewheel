import { join } from "node:path";
import { PAGE, PICTURES } from "#programs.ts";

const WIDTH = 390;
const HEIGHT = 844;
const LONG_ENOUGH_MS = 15_000;

/** A browser of a phone's size, on the control room's page. It touches the page as a person does: by its words. */
export class Phone {
	readonly #view: Bun.WebView;

	private constructor(view: Bun.WebView) {
		this.#view = view;
	}

	static async open(): Promise<Phone> {
		const view = new Bun.WebView({
			width: WIDTH,
			height: HEIGHT,
			backend: process.platform === "darwin" ? "webkit" : "chrome",
		});
		await view.navigate(PAGE);
		const phone = new Phone(view);
		// When each touch came, on the clock the studio's log uses.
		await phone.#run(`
			window.touchedMs = 0;
			addEventListener("click", () => {
				window.touchedMs = performance.timeOrigin + performance.now();
			}, true);
			// A phone's take no room.
			document.documentElement.style.scrollbarWidth = "none";
		`);
		return phone;
	}

	#run<Result>(script: string): Promise<Result> {
		return this.#view.evaluate<Result>(`(() => { ${script} })()`);
	}

	/** The language the page speaks. */
	language(): Promise<string> {
		return this.#run("return document.documentElement.lang;");
	}

	/** Whether the page has these words, anywhere. */
	has(words: string): Promise<boolean> {
		return this.#run(
			`return document.body.innerText.includes(${JSON.stringify(words)});`,
		);
	}

	async until(words: string, isThere = true): Promise<void> {
		const end = Date.now() + LONG_ENOUGH_MS;
		while ((await this.has(words)) !== isThere) {
			if (Date.now() > end) {
				await this.picture("failure");
				throw new Error(
					`the page ${isThere ? "never" : "still"} says "${words}"`,
				);
			}
			await Bun.sleep(20);
		}
	}

	/** Touches the button whose words begin like this: when it was touched. */
	async touch(words: string): Promise<number> {
		const isThere = await this.#run<boolean>(`
			document.querySelector("[data-touch]")?.removeAttribute("data-touch");
			const button = [...document.querySelectorAll("button")].find((one) =>
				one.innerText.startsWith(${JSON.stringify(words)}));
			button?.setAttribute("data-touch", "");
			button?.scrollIntoView({ block: "center" });
			return button !== undefined;
		`);
		if (!isThere) {
			await this.picture("failure");
			throw new Error(`no button "${words}"`);
		}
		await this.#view.click("[data-touch]");
		return this.#run<number>("return window.touchedMs;");
	}

	/** Writes in the field of this value. */
	async write(field: string, text: string): Promise<void> {
		const selector = `.value input[aria-label=${JSON.stringify(field)}]`;
		await this.#view.scrollTo(selector, { block: "center" });
		await this.#view.click(selector);
		await this.#view.type(text);
	}

	/** Whether a preview is there: a real picture, not an empty frame. */
	hasPreview(of: string): Promise<boolean> {
		return this.#run(`
			const image = document.querySelector('img[data-preview="${of}"]');
			return image !== null && image.complete && image.naturalWidth > 100;
		`);
	}

	/** What the preview's address is: another one for each picture. */
	previewAddress(of: string): Promise<string | null> {
		return this.#run(
			`return document.querySelector('img[data-preview="${of}"]')?.src ?? null;`,
		);
	}

	async scrollTo(place: "top" | "bottom" | number): Promise<void> {
		const y = place === "top" ? 0 : place === "bottom" ? 1e6 : place;
		await this.#run(`scrollTo(0, ${y});`);
		await Bun.sleep(100);
	}

	/** What the phone shows, in `pictures/<name>.png`. */
	async picture(name: string): Promise<void> {
		await Bun.write(
			join(PICTURES, `${name}.png`),
			await this.#view.screenshot(),
		);
	}

	close(): void {
		this.#view.close();
	}
}
