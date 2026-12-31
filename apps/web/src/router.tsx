import {
	createRootRoute,
	createRoute,
	createRouter,
	Outlet,
} from "@tanstack/react-router";
import { ControlRoom } from "#/control-room/control-room.tsx";
import { httpRoomLink } from "#/control-room/room-link.ts";

const rootRoute = createRootRoute({ component: () => <Outlet /> });

const controlRoomRoute = createRoute({
	getParentRoute: () => rootRoute,
	path: "/",
	component: () => <ControlRoom link={httpRoomLink} />,
});

export const router = createRouter({
	routeTree: rootRoute.addChildren([controlRoomRoute]),
});

declare module "@tanstack/react-router" {
	interface Register {
		router: typeof router;
	}
}
