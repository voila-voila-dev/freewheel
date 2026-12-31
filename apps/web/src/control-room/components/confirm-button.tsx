import { useEffect, useState } from "react";

const ASKS_AGAIN_FOR_MS = 4000;

/** A button for what a pocket must not do: the first tap only asks for a second one. */
export const ConfirmButton = ({
	label,
	confirm,
	className,
	isBusy,
	isDisabled,
	onConfirm,
}: {
	readonly label: string;
	readonly confirm: string;
	readonly className: string;
	readonly isBusy: boolean;
	readonly isDisabled: boolean;
	readonly onConfirm: () => void;
}) => {
	const [isAsking, setIsAsking] = useState(false);
	useEffect(() => {
		if (isAsking) {
			const timer = setTimeout(() => setIsAsking(false), ASKS_AGAIN_FOR_MS);
			return () => clearTimeout(timer);
		}
	}, [isAsking]);
	return (
		<button
			type="button"
			className={`${className} ${isAsking ? "is-asking" : ""}`}
			aria-busy={isBusy}
			disabled={isDisabled}
			onClick={() => {
				setIsAsking(!isAsking);
				if (isAsking) {
					onConfirm();
				}
			}}
		>
			{isAsking ? confirm : label}
		</button>
	);
};
