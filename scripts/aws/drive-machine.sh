#!/bin/bash
# What a `scripts/aws/harness.py drive` run adds to a machine `machine.sh` booted without an
# archive. The operator uploads this file and the archive to `ubuntu`'s home and runs each command
# over SSH as root (`sudo -n bash drive-machine.sh <command>`). Hosted machines never see it.
#
#   deliver <file> <sha256>
#                         verify that archive in `ubuntu`'s home against the checksum and unpack
#                         it into an emptied /opt/overmatch, as machine.sh's boot does a release's.
#   start-server <base64 levers> <base64 script>
#                         the server as unit `overmatch-server` under the workload's levers (shell
#                         assignments the operator quoted) and harness script, after lifting
#                         journald's line limit: a stats line carries a row per tick, about
#                         0.6 MB a second (MEASURED on a two-tank workload), past the 48 kB default.
#   serve                 (that unit's own command) the server with the levers exported.
#   server-state          `unit <state>` and, once this start's server listens, `listening seen`.
#   start-script <k> <server ip:port> <base64 script>
#                         client k as transient unit `om-client-<k>`, playing that script.
#   script-state <k>      `unit <state>` and, once the client logged its input slot, `slot`. The
#                         client's own line: its launch watchdog's error names the slot too.
#   sample <unit>...      machine.sh's 1 Hz sampler with each CPU's `/proc/stat` line after the
#                         machine's, as `cpu<n> <fields>`; `om-harness samples` prints its lines.
#   stop-clients <n>      end clients 1 to n.
#   stop-server           end the server unit, once the observation is over.
#   journal-gz <unit>     that unit's journal, kernel-time stamped, gzipped.
# A machine serves one drive after another (`harness.py session`): each start replaces the unit
# of the drive before, and stamps the wall second it began (`<unit>.since`), from which that
# unit's journal is read, so no drive reads the lines of the one before.
# A profiled drive (`harness.py drive --perf`, a server built `profiled`) adds:
#   perf-install          Linux perf, binutils (readelf), LLVM (its symbolizer) and the C
#                         library's symbols (its allocator and copies are otherwise unnamed)
#                         from the distribution's packages; before the server starts.
#   perf-start <hz>       unit `om-perf`: every CPU sampled <hz> times a second on the CPU clock
#                         (a virtual machine exposes no cycle counter), frame-pointer call chains,
#                         stamped on the monotonic clock the journal stamps its lines with. Idle
#                         CPUs are sampled too, so a sample count is a share of wall time.
#   perf-stop             end the recording.
#   threads               the server's threads, one line each: `<tid>|<name>|<on-CPU ns> <runnable
#                         and waiting for a CPU ns> <timeslices>|<voluntary and involuntary switches>`.
#   perf-text-gz          the samples as text, gzipped, each frame with its offset in its file.
#                         Without inlined frames: perf's own lookup of them (addr2line per
#                         address) did not finish in 25 minutes on a one-minute recording (MEASURED).
#   perf-symbols-gz       `shift <n>`, what a file offset in the server's code adds to become
#                         its address; then for each distinct server-binary offset in that text:
#                         the address, then its function and source line, innermost inlined
#                         frame first (LLVM's symbolizer), gzipped.
set -Eeuo pipefail

STATE=/var/lib/om-harness
INSTALL=/opt/overmatch
HOME_DIR=/home/ubuntu

cmd_deliver() {
  printf '%s  %s\n' "$2" "$HOME_DIR/$1" | sha256sum --check --strict --quiet -
  install -d -m 755 "$INSTALL"
  find "$INSTALL" -mindepth 1 -delete
  tar -xzf "$HOME_DIR/$1" --strip-components=1 -C "$INSTALL"
}

# The journal option that starts <unit>'s lines at its latest start.
since() { printf -- '--since=@%s' "$(<"$STATE/$1.since")"; }

# End a transient unit of the drive before, so its name is free; none is not an error.
retire() {
  systemctl stop "$1" 2>/dev/null || true
  systemctl reset-failed "$1" 2>/dev/null || true
}

cmd_start_server() {
  printf '%s' "$1" | base64 --decode >"$STATE/server.env"
  printf '%s' "$2" | base64 --decode >"$STATE/server.ron"
  install -m 755 "$HOME_DIR/drive-machine.sh" /usr/local/bin/om-drive
  if [[ ! -f /etc/systemd/journald.conf.d/om-harness.conf ]]; then
    install -d -m 755 /etc/systemd/journald.conf.d
    printf '[Journal]\nLineMax=16M\nRateLimitIntervalSec=0\n' >/etc/systemd/journald.conf.d/om-harness.conf
    systemctl restart systemd-journald
    useradd --system --no-create-home --shell /usr/sbin/nologin overmatch
  fi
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
  date +%s >"$STATE/overmatch-server.since"
  systemctl start overmatch-server
}

cmd_server_state() {
  local journal
  echo "unit $(systemctl is-active overmatch-server || true)"
  journal="$(journalctl -u overmatch-server "$(since overmatch-server)" --no-pager -q)"
  [[ "$journal" != *'server: starting, listening'* ]] || echo 'listening seen'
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
  retire "om-client-$k"
  date +%s >"$STATE/om-client-$k.since"
  systemd-run --quiet --unit "om-client-$k" -p User=ubuntu -p WorkingDirectory="$INSTALL" \
    --setenv=OVERMATCH_SERVER="$server" --setenv=OVERMATCH_HARNESS="$STATE/client-$k.ron" \
    --setenv=NO_COLOR=1 "$INSTALL/overmatch"
}

cmd_script_state() {
  local journal
  echo "unit $(systemctl is-active "om-client-$1" || true)"
  journal="$(journalctl -u "om-client-$1" "$(since "om-client-$1")" --no-pager -q)"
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

cmd_perf_install() {
  apt-get -o DPkg::Lock::Timeout=300 update -q
  # The image's kernel flavour decides which package carries a perf that runs on it.
  DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=300 install -y -q --no-install-recommends \
    binutils llvm libc6-dbg "linux-tools-$(uname -r)" ||
    DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=300 install -y -q --no-install-recommends \
      binutils llvm libc6-dbg linux-perf
  llvm-symbolizer --version | head -n 1
  perf --version
}

cmd_perf_start() {
  systemd-run --quiet --unit om-perf -p KillSignal=SIGINT -p TimeoutStopSec=120 --setenv=HOME=/root \
    perf record -a -g -e cpu-clock -F "$1" -k CLOCK_MONOTONIC -N -o "$STATE/perf.data"
}

cmd_threads() {
  local pid task
  pid="$(systemctl show -p MainPID --value overmatch-server)"
  for task in /proc/"$pid"/task/*; do
    printf '%s|%s|%s|%s\n' "${task##*/}" "$(<"$task/comm")" "$(<"$task/schedstat")" \
      "$(sed -n 's/^\(non\)\?voluntary_ctxt_switches:[[:space:]]*//p' "$task/status" | tr '\n' ' ')"
  done
}

cmd_perf_text() {
  HOME=/root perf script -i "$STATE/perf.data" --no-inline -F comm,pid,tid,cpu,time,period,ip,sym,dso,dsoff |
    gzip -c | tee "$STATE/perf.txt.gz"
}

cmd_perf_symbols() {
  local offset vaddr at
  # The executable segment's file offset and address: perf prints the first, the symbolizer reads the second.
  read -r offset vaddr < <(readelf -lW "$INSTALL/overmatch-server" | awk '$1 == "LOAD" && / R E / { print $2, $3; exit }')
  echo "shift $((vaddr - offset))"
  gzip -dc "$STATE/perf.txt.gz" | grep -o '(/opt/overmatch/overmatch-server+0x[0-9a-f]*)' | sort -u |
    sed 's/.*+//; s/)//' |
    while read -r at; do printf '0x%x\n' "$((at + vaddr - offset))"; done |
    llvm-symbolizer --obj="$INSTALL/overmatch-server" --addresses --inlines --demangle
}

case "${1:-}" in
  deliver) cmd_deliver "$2" "$3" ;;
  start-server) cmd_start_server "$2" "$3" ;;
  serve) cmd_serve ;;
  server-state) cmd_server_state ;;
  start-script) shift; cmd_start_script "$@" ;;
  script-state) cmd_script_state "$2" ;;
  sample)
    shift
    retire om-sampler
    systemd-run --quiet --unit om-sampler /bin/bash "$HOME_DIR/drive-machine.sh" sample-loop "$@"
    ;;
  sample-loop) shift; cmd_sample_loop "$@" ;;
  stop-clients) for k in $(seq 1 "$2"); do retire "om-client-$k"; done ;;
  stop-server) systemctl stop overmatch-server ;;
  journal-gz) journalctl -u "$2" "$(since "$2")" -o short-monotonic --no-pager -q | gzip -c ;;
  perf-install) cmd_perf_install ;;
  perf-start) cmd_perf_start "$2" ;;
  perf-stop) systemctl stop om-perf ;;
  threads) cmd_threads ;;
  perf-text-gz) cmd_perf_text ;;
  perf-symbols-gz) cmd_perf_symbols | gzip -c ;;
  *) echo "drive-machine.sh: unknown command '${1:-}'" >&2; exit 2 ;;
esac
