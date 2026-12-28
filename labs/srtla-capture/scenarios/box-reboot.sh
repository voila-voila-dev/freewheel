# The box loses power three times during a ride (kill -9), and has a new recording at each start.
LINKS=2
NEEDS_UPLOAD=1
run() {
	local reboot
	start_all 30 1 2
	for reboot in 1 2 3; do
		sleep 7
		crash_sender 1
		sleep 1
		add_recording 1 "ride-$reboot.ts" 3000000
		start_sender 1 1 2
	done
	expect_all_safe 1 180
}
