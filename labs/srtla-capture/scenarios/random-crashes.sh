# Either side crashes at random moments for a minute (KILLS_SEED, in the marks, draws the same ones again).
LINKS=2
NEEDS_UPLOAD=1
run() {
	local seed=${KILLS_SEED:-$RANDOM} number end=$((SECONDS + 60))
	mark "kills seed $seed"
	RANDOM=$seed
	add_recording 1 ride-0.ts 6000000
	start_receiver
	start_sender 1 1 2
	for ((number = 1; SECONDS < end; number++)); do
		sleep "$((RANDOM % 4)).$((RANDOM % 10))"
		case $((RANDOM % 3)) in
			0)
				crash_sender 1
				sleep "$((RANDOM % 2)).$((RANDOM % 10))"
				start_sender 1 1 2
				;;
			1)
				crash_receiver
				sleep "$((RANDOM % 4)).$((RANDOM % 10))"
				start_receiver
				;;
			2)
				crash_sender 1
				crash_receiver
				start_sender 1 1 2
				sleep "$((RANDOM % 2)).$((RANDOM % 10))"
				start_receiver
				;;
		esac
		if ((number % 4 == 0)); then add_recording 1 "ride-$number.ts" 3000000; fi
	done
	expect_all_safe 1 180
}
