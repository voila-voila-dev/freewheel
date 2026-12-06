# The box's first packet to the receiver on link 1 is lost (our join, QUIC's first Initial),
# then nothing else: the stream must start on time. M1b "start on time" criterion; link 1 carries
# the QUIC handshake (the box's default route).
LINKS=2
run() {
	in_net iptables -A FORWARD -i b1 -p udp --dport "$SRTLA_PORT" -m quota --quota 1500 -j DROP
	mark "first box packet on link 1 dropped"
	start_all 20 1 2
	sleep 22
	in_net iptables -F FORWARD
}
