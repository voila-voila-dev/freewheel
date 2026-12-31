# The box's folder, the server and a storage box, in one container, for run.sh. The storage box stands for
# Hetzner's (docs.hetzner.com, "Access with SSH/rsync/BorgBackup", read on 2026-12-31): SSH on port 23, keys only,
# SFTP and a few commands, no shell behind.
FROM debian:trixie-slim

RUN apt-get update \
	&& apt-get install --yes --no-install-recommends openssh-server openssh-client procps \
	&& rm -rf /var/lib/apt/lists/* /etc/ssh/ssh_host_* \
	&& mkdir -p /run/sshd

COPY storage-box-shell /usr/local/bin/storage-box-shell
COPY sshd_config /etc/ssh/storage_box_config
RUN echo /usr/local/bin/storage-box-shell >> /etc/shells \
	&& useradd --create-home --home-dir /storage --shell /usr/local/bin/storage-box-shell storage \
	&& usermod --password '*' storage
