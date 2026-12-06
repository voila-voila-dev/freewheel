# The receiver's first answer on link 1 is lost (our accept, QUIC's Initial + Handshake answer),
# then nothing else: the stream must start on time. M1b "start on time" criterion; link 1 carries
# the QUIC handshake (the box's default route).
LINKS=2
run() {
	in_net iptables -A FORWARD -i s1 -p udp --sport "$SRTLA_PORT" -m quota --quota 1500 -j DROP
	mark "first server answer on link 1 dropped"
	start_all 20 1 2
	sleep 22
	in_net iptables -F FORWARD
}
