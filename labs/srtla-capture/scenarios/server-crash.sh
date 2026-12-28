# The server crashes twice during an upload (kill -9), once for long.
LINKS=2
NEEDS_UPLOAD=1
run() {
	add_recording 1 before.ts 10000000
	start_all 30 1 2
	sleep 7
	crash_receiver
	sleep 1
	start_receiver
	sleep 7
	crash_receiver
	sleep 12
	start_receiver
	expect_all_safe 1 180
}
