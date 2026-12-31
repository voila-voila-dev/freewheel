# The box and the server, each in its network namespace of one container, for run.sh.
FROM debian:trixie-slim

RUN apt-get update \
	&& apt-get install --yes --no-install-recommends curl iproute2 jq procps sqlite3 \
	&& rm -rf /var/lib/apt/lists/*
