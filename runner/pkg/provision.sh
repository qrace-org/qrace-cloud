#!/bin/sh
# This code is part of qrace.
#
# (C) Copyright Chalmers Next Labs AB 2026
#
# This code is licensed under the Apache License, Version 2.0. You may
# obtain a copy of this license in the LICENSE file in the root directory
# of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
#
# Any modifications or derivative works of this code must retain this
# copyright notice, and modified files need to carry a notice indicating
# that they have been altered from the originals.

# Creates a backend instance: `qrace-runner provision <name> [--device D] [--port P] [--mss-url URL]
# [--folder F]`, D being cluster, a device on Qblox clusters, or sim_1q or sim_2q, a simulated one with
# one transmon, or two and their coupler. Writes runner.env, a key pair and the example configs, and
# leaves an existing instance alone.
#
# As root it makes a service: <name> is its DEFAULT_PREFIX, which names /etc/qrace-runner/<name>,
# /var/lib/qrace-runner/<name> and the qrace-runner@<name> service, or on macOS
# /usr/local/etc/qrace-runner/<name>, /usr/local/var/qrace-runner/<name> and a LaunchDaemon. With
# --folder anyone makes an instance of their own in F/<name>, which they alone can read. Started with
# --host 127.0.0.1 it answers this computer alone, and the key client.key is taken from nowhere else.

set -e
# with it, cd would print where it went
unset CDPATH

share_dir=$(cd "$(dirname "$0")" && pwd)
if [ "$(uname -s)" = Darwin ]; then
	etc_dir=/usr/local/etc/qrace-runner
	var_dir=/usr/local/var/qrace-runner
	mss_dir=/usr/local/etc/tergite-mss
	group=_qrace_runner
else
	etc_dir=/etc/qrace-runner
	var_dir=/var/lib/qrace-runner
	mss_dir=/etc/tergite-mss
	group=qrace-runner
fi
examples=$share_dir/examples

main() {
	name=$1
	[ -n "$name" ] || fail "usage: qrace-runner provision <name> [--device D] [--port P] [--mss-url URL] [--folder F]"
	shift
	case $name in
		*[!A-Za-z0-9_-]*) fail "the name '$name' may only have letters, digits, _ and -" ;;
	esac

	device=cluster
	port=8010
	mss_url=http://localhost:8002
	folder=
	while [ $# -gt 0 ]; do
		case $1 in
			--device) device=$2 ;;
			--port) port=$2 ;;
			--mss-url) mss_url=$2 ;;
			--folder) folder=$2 ;;
			*) fail "unknown option $1" ;;
		esac
		shift 2
	done
	case $folder in
		'' | /*) ;;
		*) folder=$PWD/$folder ;;
	esac
	check_values "$port" "$mss_url" "$folder"
	if [ -n "$folder" ]; then
		mkdir -p "$folder"
		dir=$(cd "$folder" && pwd)/$name
		data=$dir/data
	else
		check_service
		dir=$etc_dir/$name
		data=$var_dir/$name
	fi

	# minimal Fedora has no hostname command
	host=$(hostname -f 2>/dev/null || uname -n)
	[ -z "$folder" ] || host=localhost
	[ -f "$dir/runner.env" ] && {
		echo "qrace-runner: $dir/runner.env exists; leaving the instance '$name' alone"
		exit 0
	}

	umask 027
	[ -z "$folder" ] || umask 077
	mkdir -p "$dir" "$data/storage"
	if [ -n "$folder" ]; then
		chmod 0700 "$dir"
	else
		chown "root:$group" "$dir"
		chown -R "$group:$group" "$data"
	fi
	copy_examples "$device"
	# MSS knows the backend by its DEFAULT_PREFIX; the first name is [general_config]'s
	awk -v name="$name" '!is_named && /^name = / { print "name = \"" name "\""; is_named = 1; next } { print }' \
		"$dir/runner_config.toml" >"$dir/runner_config.toml.new"
	mv "$dir/runner_config.toml.new" "$dir/runner_config.toml"

	key_password=$(get_secret)
	# its progress dots kept quiet, as macOS's LibreSSL has no -quiet
	errors=$(openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:4096 -aes-256-cbc \
		-pass "pass:$key_password" -out "$dir/private-runner-key.pem" 2>&1 >/dev/null) || fail "$errors"
	openssl rsa -pubout -passin "pass:$key_password" \
		-in "$dir/private-runner-key.pem" -out "$dir/public-runner-key.pem" 2>/dev/null
	# genpkey writes 0600 whatever the umask, which the service, in the group, could not read
	chmod 0640 "$dir/private-runner-key.pem"
	# an MSS on this machine, as the tergite-mss package installs it
	if [ -f "$mss_dir/public-mss-key.pem" ]; then
		cp "$mss_dir/public-mss-key.pem" "$dir/public-mss-key.pem"
	elif [ -n "$folder" ]; then
		# the backend starts with a key of MSS's only; until there is one, its own stands in
		cp "$dir/public-runner-key.pem" "$dir/public-mss-key.pem"
	fi
	clients=
	if [ -n "$folder" ]; then
		register_owner
		clients="QRACE_RUNNER_CLIENTS_FILE=$dir/clients.toml"
	fi

	# written last and whole: its existence is what says the instance is provisioned
	cat >"$dir/runner.env.new" <<-EOF
		# Written by qrace-runner provision. Every other setting, and what it does, is in
		# $share_dir/env.example.
		QRACE_RUNNER_DEFAULT_PREFIX=$name
		QRACE_RUNNER_APP_SETTINGS=production
		QRACE_RUNNER_PORT=$port
		QRACE_RUNNER_MACHINE_ROOT_URL=http://$host:$port
		QRACE_RUNNER_MSS_MACHINE_ROOT_URL=$mss_url

		QRACE_RUNNER_STORAGE_ROOT=$data/storage
		QRACE_RUNNER_BOOKING_DB_URL=sqlite:///$data/booking.db
		QRACE_RUNNER_JWT_SECRET=$(get_secret)

		QRACE_RUNNER_PRIVATE_KEY_FILE=$dir/private-runner-key.pem
		QRACE_RUNNER_PRIVATE_KEY_PASSWORD=$key_password
		QRACE_RUNNER_MSS_PUBLIC_KEY_PATH=$dir/public-mss-key.pem
		$clients

		QRACE_RUNNER_CONFIG=$dir/runner_config.toml
		QRACE_RUNNER_CALIBRATION_SEED=$data/calibration.seed.toml
		QRACE_RUNNER_HARDWARE_CONFIG_FILE=$dir/hardware-config.json
		QRACE_RUNNER_INSTRUMENTS_FILE=$dir/instruments.yml
		QRACE_RUNNER_CALIBRATION_DEVICE_CONFIG_FILE=$dir/device_config.calib.toml
		QRACE_RUNNER_CALIBRATION_NODE_CONFIG_FILE=$dir/node_config.calib.toml
		QRACE_RUNNER_CALIBRATION_SPI_CONFIG_FILE=$dir/spi_config.calib.toml
	EOF
	if [ -n "$folder" ]; then
		chmod -R go= "$dir"
	else
		chgrp -R "$group" "$dir"
	fi
	mv "$dir/runner.env.new" "$dir/runner.env"
	if [ -n "$folder" ]; then
		cat <<-EOF
			qrace-runner: made '$name' in $dir. Start it with
			  qrace-runner start --host 127.0.0.1 --env-file $dir/runner.env
			and use it from this computer at http://localhost:$port as the client 'me', with the key
			$dir/client.key.
		EOF
		exit 0
	fi

	if [ "$(uname -s)" = Darwin ]; then
		plist=/Library/LaunchDaemons/se.chalmersnextlabs.qrace-runner.$name.plist
		sed "s/@NAME@/$name/g" "$share_dir/launchd.plist" >"$plist"
		chmod 0644 "$plist"
		start="launchctl bootstrap system $plist"
	else
		start="systemctl enable --now qrace-runner@$name"
	fi

	cat <<-EOF
		qrace-runner: provisioned '$name' in $dir.
		- Give MSS this backend: copy $dir/public-runner-key.pem to the MSS machine and add
		  [[backends]]
		  name = "$name"
		  url = "http://$host:$port"
		  public_key_path = "<where you copied public-runner-key.pem>"
		- Copy MSS's public-mss-key.pem to $dir/public-mss-key.pem, unless it is there already.
		- Edit the configs in $dir for the device, and its starting calibration in
		  $data/calibration.seed.toml, which recalibrations rewrite; then start it: $start
	EOF
}

# refuses what would break a line of runner.env, or the URL of the database
check_values() {
	new_line='
'
	for value in "$@"; do
		case $value in
			*[\"\'\\\$\`\ \?]* | *"$new_line"*)
				fail "'$value' has a quote, backslash, dollar, question mark, space or new line"
				;;
		esac
	done
}

# refuses to make a service where there is none of root's, or of the package's, to run it
check_service() {
	[ "$(id -u)" = 0 ] || fail "a service is made by root: run it with sudo, or give a --folder of yours"
	probe=$(mktemp)
	chgrp "$group" "$probe" 2>/dev/null || {
		rm -f "$probe"
		fail "there is no group $group: install the package that makes a service, or give a --folder of yours"
	}
	rm -f "$probe"
}

# makes a key for who provisions, and lets it in from this computer for a year
register_owner() {
	(umask 077 && openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out "$dir/client.key" 2>/dev/null)
	openssl pkey -in "$dir/client.key" -pubout -out "$dir/client.pem"
	# GNU's date, or macOS's
	expiry=$(date -u -d '+365 days' +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || date -u -v+365d +%Y-%m-%dT%H:%M:%SZ)
	cat >"$dir/clients.toml" <<-EOF
		[clients.me]
		public_key_path = "client.pem"
		expires_at = $expiry
		networks = ["127.0.0.1/32", "::1/128"]
		is_pulse_allowed = true
	EOF
}

copy_examples() {
	case $1 in
		cluster)
			install -m 0640 "$examples/runner_config.example.toml" "$dir/runner_config.toml"
			install_seed "$examples/calibration.seed.example.toml"
			install -m 0640 "$examples/hardware-config.example.json" "$dir/hardware-config.json"
			install -m 0640 "$examples/instruments.example.yml" "$dir/instruments.yml"
			install -m 0640 "$examples/calib_device_config.example.toml" "$dir/device_config.calib.toml"
			install -m 0640 "$examples/node_config.example.toml" "$dir/node_config.calib.toml"
			install -m 0640 "$examples/spi_config.example.toml" "$dir/spi_config.calib.toml"
			;;
		sim_1q)
			install -m 0640 "$examples/runner_config.simq1.toml" "$dir/runner_config.toml"
			install_seed "$examples/sim_1q.seed.toml"
			copy_simulator_examples
			;;
		sim_2q)
			install -m 0640 "$examples/runner_config.simq2.toml" "$dir/runner_config.toml"
			install_seed "$examples/sim_2q.seed.toml"
			copy_simulator_examples
			;;
		*) fail "qrace-runner knows no device '$1'; it takes cluster, sim_1q or sim_2q" ;;
	esac
}

# a simulated device's dummy clusters, whose chip its backend config holds, and the configs
# qrace-tuner recalibrates it with
copy_simulator_examples() {
	install -m 0640 "$examples/dummy-hardware-config.json" "$dir/hardware-config.json"
	install -m 0640 "$examples/dummy-instruments.yml" "$dir/instruments.yml"
	install -m 0640 "$examples/chip_calib_device_config.toml" "$dir/device_config.calib.toml"
	install -m 0640 "$examples/chip_node_config.toml" "$dir/node_config.calib.toml"
	install -m 0640 "$examples/dummy_spi_config.calib.toml" "$dir/spi_config.calib.toml"
}

# the seed in the data folder, the service's own, as each recalibration rewrites it and
# writes the tuner's results beside it, where /etc is read-only to the service
install_seed() {
	install -m 0640 "$1" "$data/calibration.seed.toml"
	[ -n "$folder" ] || chown "$group:$group" "$data/calibration.seed.toml"
}

get_secret() {
	od -An -N24 -tx1 /dev/urandom | tr -d ' \n'
}

fail() {
	echo "qrace-runner: $1" >&2
	exit 1
}

main "$@"
