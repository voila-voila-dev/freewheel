# In the evening the box is plugged in: three recordings wait, no stream, the network then the server come late.
LINKS=2
NEEDS_UPLOAD=1
run() {
	add_recording 1 morning.ts 8000000
	add_recording 1 noon.ts 12000000
	add_recording 1 evening.ts 5000000
	start_sender 1
	sleep 3
	# No SIGHUP: the box finds its modems by itself.
	write_sender_ips 1 1 2
	mark "links 1 2 appear"
	sleep 5
	start_receiver
	expect_all_safe 1 180
}
