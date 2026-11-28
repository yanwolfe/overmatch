#!/bin/bash
# What a `scripts/aws/harness.py drive` run adds to a machine `machine.sh` booted without an
# archive. The operator uploads this file and the archive to `ubuntu`'s home and runs each command
# over SSH as root (`sudo -n bash drive-machine.sh <command>`). Hosted machines never see it.
#
#   deliver <sha256>      verify archive.tar.gz against that checksum and unpack it into
#                         /opt/overmatch, as machine.sh's boot does a release's.
#   start-server <base64 levers> <base64 script>
#                         the server as unit `overmatch-server` under the workload's levers (shell
#                         assignments the operator quoted) and harness script, after lifting
#                         journald's line limit: a stats line carries a row per tick, about
#                         0.6 MB a second (MEASURED on a two-tank workload), past the 48 kB default.
#   serve                 (that unit's own command) the server with the levers exported.
#   start-script <k> <server ip:port> <base64 script>
#                         client k as transient unit `om-client-<k>`, playing that script.
#   script-state <k>      `unit <state>` and, once the client logged its input slot, `slot`. The
#                         client's own line: its launch watchdog's error names the slot too.
#   sample <unit>...      machine.sh's 1 Hz sampler with each CPU's `/proc/stat` line after the
#                         machine's, as `cpu<n> <fields>`; `om-harness samples` prints its lines.
#   stop-server           end the server unit, once the observation is over.
#   journal-gz <unit>     that unit's journal, kernel-time stamped, gzipped.
set -Eeuo pipefail

STATE=/var/lib/om-harness
INSTALL=/opt/overmatch
HOME_DIR=/home/ubuntu

cmd_deliver() {
  printf '%s  %s\n' "$1" "$HOME_DIR/archive.tar.gz" | sha256sum --check --strict --quiet -
  install -d -m 755 "$INSTALL"
  tar -xzf "$HOME_DIR/archive.tar.gz" --strip-components=1 -C "$INSTALL"
}

cmd_start_server() {
  printf '%s' "$1" | base64 --decode >"$STATE/server.env"
  printf '%s' "$2" | base64 --decode >"$STATE/server.ron"
  install -m 755 "$HOME_DIR/drive-machine.sh" /usr/local/bin/om-drive
  install -d -m 755 /etc/systemd/journald.conf.d
  printf '[Journal]\nLineMax=16M\nRateLimitIntervalSec=0\n' >/etc/systemd/journald.conf.d/om-harness.conf
  systemctl restart systemd-journald
  useradd --system --no-create-home --shell /usr/sbin/nologin overmatch
  cat >/etc/systemd/system/overmatch-server.service <<UNIT
[Unit]
Description=Overmatch dedicated server, a harness drive workload
Wants=network-online.target
After=network-online.target

[Service]
User=overmatch
NoNewPrivileges=yes
WorkingDirectory=$INSTALL
Environment=NO_COLOR=1
ExecStart=/usr/local/bin/om-drive serve
LogRateLimitIntervalSec=0
UNIT
  systemctl daemon-reload
  systemctl start overmatch-server
}

cmd_serve() {
  set -a
  # shellcheck disable=SC1091 # Written by start-server from the operator's quoted assignments.
  . "$STATE/server.env"
  set +a
  exec "$INSTALL/overmatch-server"
}

cmd_start_script() {
  local k="$1" server="$2"
  printf '%s' "$3" | base64 --decode >"$STATE/client-$k.ron"
  systemd-run --quiet --unit "om-client-$k" -p User=ubuntu -p WorkingDirectory="$INSTALL" \
    --setenv=OVERMATCH_SERVER="$server" --setenv=OVERMATCH_HARNESS="$STATE/client-$k.ron" \
    --setenv=NO_COLOR=1 "$INSTALL/overmatch"
}

cmd_script_state() {
  local journal
  echo "unit $(systemctl is-active "om-client-$1" || true)"
  journal="$(journalctl -u "om-client-$1" --no-pager -q)"
  [[ "$journal" != *'harness: input slot app_s='* ]] || echo 'slot seen'
}

# One line per second: `<boot s> <unit>=<cpu usec>,<rss kB> ... cpu <fields> cpu0 <fields> ...`.
# Builtins only inside the loop, so the sampler's own cost stays out of what it samples.
cmd_sample_loop() {
  local units=("$@") pids=() unit line key value cpu rss stat word up _
  for unit in "${units[@]}"; do pids+=("$(systemctl show -p MainPID --value "$unit")"); done
  while :; do
    read -r up _ </proc/uptime
    line="$up"
    for i in "${!units[@]}"; do
      cpu=- rss=-
      while read -r key value; do
        [[ "$key" == usage_usec ]] && cpu="$value" && break
      done <"/sys/fs/cgroup/system.slice/${units[$i]}.service/cpu.stat" || true
      while read -r key value _; do
        [[ "$key" == VmRSS: ]] && rss="$value" && break
      done <"/proc/${pids[$i]}/status" || true
      line+=" ${units[$i]}=$cpu,$rss"
    done
    stat=''
    while read -r word value; do
      [[ "$word" == cpu* ]] || break
      stat+=" $word $value"
    done </proc/stat
    printf '%s%s\n' "$line" "$stat" >>"$STATE/samples"
    sleep 1
  done
}

case "${1:-}" in
  deliver) cmd_deliver "$2" ;;
  start-server) cmd_start_server "$2" "$3" ;;
  serve) cmd_serve ;;
  start-script) shift; cmd_start_script "$@" ;;
  script-state) cmd_script_state "$2" ;;
  sample) shift; systemd-run --quiet --unit om-sampler /bin/bash "$HOME_DIR/drive-machine.sh" sample-loop "$@" ;;
  sample-loop) shift; cmd_sample_loop "$@" ;;
  stop-server) systemctl stop overmatch-server ;;
  journal-gz) journalctl -u "$2" -o short-monotonic --no-pager -q | gzip -c ;;
  *) echo "drive-machine.sh: unknown command '${1:-}'" >&2; exit 2 ;;
esac
