#!/bin/bash
# machine.sh: from a bare Ubuntu 26.04 to packed frame timings on an NVIDIA T4, with nobody watching.
#
#   sudo bash machine.sh install [card|software]   once, beside the files below: makes the unit `cloud-frames`, starts it
#   cat /opt/cloud-frames/state                    one line, always: <UTC> <step> <running|done|failed|rebooting> <detail>
#   /opt/cloud-frames/results.tar.gz               rewritten after every measuring step, so a part is there early
#
# The last line is `finish done ...` or `finish failed ...`. The unit starts at every boot and goes on at the first step
# that is not done, so a reboot for the driver costs one step's repeat. Every step has a time limit (STEPS).
#
# Beside it: read.py, and one client-<arm>.tar.gz(.sha256) for each arm (hosted/build.yml): program, text assets, and the sha256
# of every LFS asset, which this script takes out of the public releases. An arm that is not there is skipped and named in the
# last line.
#
# `card` is the rented machine. `software` is the free rehearsal on a hosted machine: Mesa's lavapipe in the T4's place, the
# dummy X driver in NVIDIA's, a pretended reboot, short runs; everything else is the same code.
#
# WHO DREW THE FRAME: the Vulkan loader is shown NVIDIA's driver file alone (VK_DRIVER_FILES) and wgpu Vulkan alone, so there
# is nothing to fall back to: without the card the game stops at its start. Each run's own log must then name the card
# (`check_adapter`), and nvidia-smi lists the game among the card's processes (results/*/card.txt).
#
# WHY A SHOWN WINDOW and not the frame harness's offscreen mode: on Vulkan nothing but the window's swapchain makes the
# processor wait for the card (wgpu-hal 30.0.2, vulkan/swapchain/native.rs, `acquire`; Bevy 0.20.1 acquires no texture for a
# window that no camera draws to, view/window/mod.rs, `prepare_windows`). Offscreen, a loop faster than the card would run ahead
# of it, and a frame's time would be the processor's alone. So the window is shown on the card's own X server, made as large as
# the harness's image (2560x1440), its frames presented without waiting for a display.
set -uo pipefail
export LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1 # an install must not restart this unit

HERE=/opt/cloud-frames
IN=$HERE/in OUT=$HERE/results GAMES=$HERE/games RELEASES=$HERE/releases
RELEASE_URL=https://github.com/yanwolfe/overmatch/releases/download
SMOKED=v0.7.0-alpha.32
# The LFS assets of every arm are in one of these (checked by sha256 when an arm is put together).
SOURCES="v0.7.0-alpha.30 v0.7.0-alpha.31"
# Canonical's build of NVIDIA's data-centre driver, with modules made for each of its AWS kernels: nothing is compiled here.
DRIVER=580-server
SCREEN=:7
CAP_MIN=180     # the machine's whole life, armed by the caller's user-data and again here
RESERVE_MIN=12  # kept free at the end, to pack and to be fetched

MODE=$(cat "$HERE/mode" 2>/dev/null || echo card)
PLAYER=$(cat "$HERE/player" 2>/dev/null || echo ubuntu)

# <step> <limit s> <must|may>: a `must` that fails ends the visit, a `may` is named in the last line.
STEPS="packages 900 must
driver 900 must
tune 120 must
screen 180 must
games 900 must
smoke 1800 may
picture 600 may
contact 3000 may
arms 1500 may
paint 2100 may
barrel 1200 may
effects 600 may"

state() { printf '%s %s %s %s\n' "$(date -u +%FT%TZ)" "$1" "$2" "${3:-}" | tee -a "$HERE/history" >"$HERE/state.new"; mv "$HERE/state.new" "$HERE/state"; }
die() { echo "FAILED: $*"; echo "$*" >"$HERE/why"; exit 1; }
skip() { echo "SKIPPED: $*"; echo "$*" >"$HERE/why"; exit 3; }
minutes_left() { echo $(( ($(cat "$HERE/deadline") - $(date +%s)) / 60 - RESERVE_MIN )); }
apt() { apt-get -o DPkg::Lock::Timeout=300 -o Acquire::Retries=3 -o Acquire::http::Timeout=30 "$@"; }

# ---------------------------------------------------------------------------------------------- the unit and the guard

install_units() {
  MODE=${1:-card}
  [[ $MODE == card || $MODE == software ]] || { echo "usage: machine.sh install [card|software]" >&2; exit 2; }
  local from; from=$(cd "$(dirname "$0")" && pwd)
  mkdir -p "$HERE" "$IN" "$OUT" "$GAMES" "$RELEASES" "$HERE/done"
  [[ $from == "$IN" ]] || cp -r "$from/." "$IN/"
  echo "$MODE" >"$HERE/mode"
  echo "${SUDO_USER:-ubuntu}" >"$HERE/player"
  chown -R "${SUDO_USER:-ubuntu}" "$OUT"
  # Counted from the boot, as the caller's user-data counts it.
  [[ -s $HERE/deadline ]] || echo $(( $(date +%s) - $(cut -d. -f1 /proc/uptime) + CAP_MIN * 60 )) >"$HERE/deadline"
  # The dead man's switch: a scheduled power-off does not outlive a reboot, so a unit arms what is left of it at each boot.
  # The machine is launched with shutdown behaviour `terminate`, so the power-off deletes it and its disk.
  cat >/etc/systemd/system/cloud-frames-guard.service <<UNIT
[Unit]
Description=This machine powers itself off at its deadline
[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/bin/bash $IN/machine.sh guard
[Install]
WantedBy=multi-user.target
UNIT
  cat >/etc/systemd/system/cloud-frames.service <<UNIT
[Unit]
Description=Frame timings, unattended
Wants=network-online.target
After=network-online.target cloud-frames-guard.service
[Service]
Type=exec
ExecStart=/bin/bash $IN/machine.sh visit
KillMode=control-group
TimeoutStopSec=30
[Install]
WantedBy=multi-user.target
UNIT
  systemctl daemon-reload
  systemctl enable cloud-frames-guard.service cloud-frames.service
  systemctl restart cloud-frames-guard.service || { echo "the dead man's switch is not armed" >&2; exit 1; }
  state install running "$MODE, off at $(date -u -d "@$(cat "$HERE/deadline")" +%FT%TZ)"
  systemctl restart --no-block cloud-frames.service
}

guard() {
  local left=$(( ($(cat "$HERE/deadline") - $(date +%s)) / 60 ))
  shutdown -h "+$(( left > 1 ? left : 1 ))"
}

visit() {
  local step limit need status failed="" skipped=""
  [[ -f $HERE/finished ]] && return
  while read -r step limit need; do
    [[ -f $HERE/done/$step ]] && continue
    : >"$HERE/why"
    state "$step" running "at most $limit s, $(minutes_left) min left"
    echo "===== $(date -u +%T) $step" >>"$HERE/log"
    timeout -k 20 "$limit" /bin/bash "$IN/machine.sh" step "$step" </dev/null >>"$HERE/log" 2>&1
    status=$?
    pkill -x overmatch; pkill -CONT -x 'overmatch|runuser'; pkill -f 'nvidia-smi --query-gpu' # what a killed step may leave
    case $status in
      0) state "$step" "done" "" ;;
      3) skipped+=" $step"; state "$step" skipped "$(tail -n 1 "$HERE/why")" ;;
      75) state "$step" rebooting "$(tail -n 1 "$HERE/why")"; pack; restart_machine; sleep 300; return ;;
      *)
        failed+=" $step"
        [[ $status == 124 || $status == 137 ]] && echo "over its $limit s" >"$HERE/why"
        state "$step" failed "$(tail -n 1 "$HERE/why")"
        [[ $need == must ]] && { pack; finish failed "$step: $(tail -n 1 "$HERE/why")"; return; } ;;
    esac
    [[ $status == 0 ]] && touch "$HERE/done/$step"
    [[ $need == may ]] && pack
  done <<<"$STEPS"
  if [[ -n $failed ]]; then finish failed "steps that failed:$failed${skipped:+; skipped:$skipped}"; else finish "done" "every step${skipped:+ but skipped:$skipped}"; fi
}

finish() { # the state says so only when the last pack is on disk
  touch "$HERE/finished"; echo "$1: $2" | tee "$OUT/verdict.txt" >>"$HERE/log"
  state pack running ""; pack; state finish "$1" "$2"
}

# The one reboot a visit may take, for a kernel the driver's modules exist for.
restart_machine() { if [[ $MODE == card ]]; then systemctl reboot; else systemctl restart --no-block cloud-frames.service; fi; }

pack() {
  timeout 120 python3 "$IN/read.py" "$OUT" >"$OUT/summary.txt" 2>&1
  cp "$HERE/history" "$HERE/state" "$HERE/log" "$OUT/" 2>/dev/null
  tar -C "$HERE" -czf "$HERE/results.new" results && mv "$HERE/results.new" "$HERE/results.tar.gz" && chmod 644 "$HERE/results.tar.gz"
}

# ---------------------------------------------------------------------------------------------- the machine

step_packages() {
  if [[ $MODE == card ]]; then # nothing else may take the processor or the package lock while frames are timed
    systemctl mask --now apt-daily.timer apt-daily.service apt-daily-upgrade.timer apt-daily-upgrade.service \
      unattended-upgrades.service snapd.service snapd.socket 2>&1 | tail -n 2
  fi
  . /etc/os-release; echo "$PRETTY_NAME, kernel $(uname -r), $(nproc) processors, $(free -m | awk '/Mem:/{print $2}') MB"
  [[ $MODE == card ]] && timeout 180 cloud-init status --wait >/dev/null
  local tries=0
  until apt update -q; do tries=$((tries + 1)); ((tries < 5)) || die "the package lists do not load"; sleep 10; done
  # The game links libasound and opens the X11, xkbcommon and Vulkan libraries by name when it starts.
  local all=(ca-certificates curl python3 python3-pil pciutils libasound2t64 libudev1 libvulkan1 vulkan-tools xdotool
    libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libxkbcommon0 libxkbcommon-x11-0 xserver-xorg-core
    xserver-xorg-video-dummy x11-utils x11-xserver-utils)
  [[ $MODE == software ]] && all+=(mesa-vulkan-drivers)
  apt install -y -q --no-install-recommends "${all[@]}" || die "the packages did not install"
}

step_driver() {
  local kernel modules rest
  kernel=$(uname -r) modules=linux-modules-nvidia-$DRIVER-open rest="libnvidia-gl-$DRIVER nvidia-utils-$DRIVER nvidia-compute-utils-$DRIVER xserver-xorg-video-nvidia-$DRIVER"
  if [[ $MODE == software ]]; then
    # shellcheck disable=SC2086 # $rest is a list of names
    apt-get install --simulate -q --no-install-recommends linux-aws "$modules-aws" $rest | grep -E '^Inst .*(nvidia|linux-image)' | cut -d' ' -f2,3 \
      || die "the driver's packages do not resolve on this image"
    [[ -f $HERE/rebooted ]] || { touch "$HERE/rebooted"; echo "a pretended reboot" >"$HERE/why"; exit 75; }
    return 0
  fi
  lspci -d 10de: ; [[ -n $(lspci -d 10de:) ]] || die "no NVIDIA card on this machine"
  # shellcheck disable=SC2086 # $rest is a list of names
  if apt-cache show "$modules-$kernel" >/dev/null 2>&1 && apt install -y -q --no-install-recommends "$modules-$kernel" $rest \
    && modprobe nvidia && modprobe nvidia-modeset && nvidia-smi; then
    modprobe nvidia-drm || echo "nvidia-drm does not load; the X driver works without it"
    usermod -aG video,render "$PLAYER"
    return 0
  fi
  dmesg | grep -iE 'nvrm|nvidia' | tail -n 20
  [[ -f $HERE/rebooted ]] && die "the NVIDIA driver does not load on kernel $kernel, after a reboot too"
  # shellcheck disable=SC2086
  apt install -y -q --no-install-recommends linux-aws "$modules-aws" $rest || die "neither the running kernel's nor the newest kernel's modules install"
  touch "$HERE/rebooted"; echo "no working modules for kernel $kernel; the newest kernel and its modules are in" >"$HERE/why"
  exit 75
}

step_tune() {
  [[ $MODE == software ]] && { nproc; return 0; }
  local top
  systemctl start nvidia-persistenced || nvidia-smi -pm 1
  # The highest clocks held, so that a card half idle behind a slow processor does not clock down and stretch its own times.
  # Its 70 W limit still lowers them under load: the sampler records what they were.
  top=$(nvidia-smi --query-supported-clocks=mem,gr --format=csv,noheader,nounits | sort -t, -k1,1nr -k2,2nr | head -n 1 | tr -d ' ')
  echo "highest clocks: memory,graphics $top"
  nvidia-smi -ac "$top"; nvidia-smi -lgc "${top#*,},${top#*,}"
  nvidia-smi -q >"$OUT/nvidia-smi.txt"; nvidia-smi --query-gpu=name,driver_version,vbios_version,pcie.link.gen.current,pcie.link.width.current,clocks.gr,clocks.mem,power.limit --format=csv | tee "$OUT/card.csv"
  grep -m1 'model name' /proc/cpuinfo | tee "$OUT/processor.txt"
}

icd() { if [[ $MODE == card ]]; then echo /usr/share/vulkan/icd.d/nvidia_icd.json; else ls /usr/share/vulkan/icd.d/lvp_icd*.json | head -n 1; fi; }

# A real X server on the card: NVIDIA's X driver lets the card itself present, and a server started without a display does not
# hold frames to one a second (driver README, LimitFrameRateWhenHeadless). If it does not start, the dummy X driver is tried and
# the log says so: whether NVIDIA's Vulkan can present there is not documented, and `presents` finds out.
step_screen() {
  local bus
  [[ -f $(icd) ]] || die "no Vulkan driver file at $(icd)"
  if [[ $MODE == card ]]; then
    bus=$(nvidia-smi --query-gpu=pci.bus_id --format=csv,noheader | head -n 1) # 00000000:00:1E.0
    [[ $bus =~ ^[0-9A-Fa-f]+:([0-9A-Fa-f]+):([0-9A-Fa-f]+)\.([0-9]+)$ ]] || die "unreadable bus id '$bus'"
    start_x nvidia "BusID \"PCI:$((16#${BASH_REMATCH[1]})):$((16#${BASH_REMATCH[2]})):${BASH_REMATCH[3]}\"" && presents Tesla && return 0
    echo "NVIDIA's X driver does not serve; trying the dummy one"
    start_x dummy "VideoRam 256000" && presents Tesla && return 0
    die "the T4 presents to no X server: $(grep -m1 '(EE)' "$OUT/Xorg-nvidia.log"); $(grep -m1 -iE 'error|failed' "$OUT/vulkaninfo.txt")"
  fi
  start_x dummy "VideoRam 256000" || die "no X server: $(grep -m1 '(EE)' "$OUT/Xorg-dummy.log")"
  # A T4 has no output at all, so the rehearsal takes the dummy's away too.
  DISPLAY=$SCREEN xrandr --output "$(DISPLAY=$SCREEN xrandr | awk '/ connected/{print $1; exit}')" --off --fb 3840x2160
  presents llvmpipe || die "lavapipe presents to no X server"
}

start_x() { # start_x <X driver> <a line for its device>
  local conf=$HERE/xorg-$1.conf log=$OUT/Xorg-$1.log
  cat >"$conf" <<X
Section "ServerFlags"
  Option "AutoAddGPU" "false"
  Option "AutoAddDevices" "false"
  Option "BlankTime" "0"
  Option "StandbyTime" "0"
  Option "SuspendTime" "0"
  Option "OffTime" "0"
EndSection
Section "Files"
  ModulePath "/usr/lib/x86_64-linux-gnu/nvidia/xorg"
  ModulePath "/usr/lib/xorg/modules"
EndSection
Section "Device"
  Identifier "card"
  Driver "$1"
  $2
EndSection
Section "Screen"
  Identifier "screen"
  Device "card"
  DefaultDepth 24
  Option "AllowEmptyInitialConfiguration" "true"
  Option "LimitFrameRateWhenHeadless" "false"
  SubSection "Display"
    Depth 24
    Virtual 3840 2160
  EndSubSection
EndSection
X
  systemctl stop cloud-frames-x.service 2>/dev/null; systemctl reset-failed cloud-frames-x.service 2>/dev/null
  systemd-run --unit cloud-frames-x --collect /usr/lib/xorg/Xorg "$SCREEN" vt7 -novtswitch -sharevts -noreset -nolisten tcp -ac \
    -config "$conf" -logfile "$log" || return 1
  for _ in $(seq 30); do DISPLAY=$SCREEN xdpyinfo >/dev/null 2>&1 && break; sleep 1; done
  DISPLAY=$SCREEN xdpyinfo >/dev/null 2>&1 || { tail -n 30 "$log"; return 1; }
  DISPLAY=$SCREEN xset s off
  DISPLAY=$SCREEN xrandr | head -n 4
}

presents() { # presents <name>: Vulkan lists that device, and it can show a window here without waiting for a display
  local shown
  as_player vulkaninfo >"$OUT/vulkaninfo.txt" 2>&1
  grep -E 'deviceName|driverInfo|deviceType' "$OUT/vulkaninfo.txt" | sort -u
  shown=$(sed -n '/^Presentable Surfaces/,/^Device Properties/p' "$OUT/vulkaninfo.txt")
  grep -q "deviceName.*$1" "$OUT/vulkaninfo.txt" && grep -q "GPU id.*$1" <<<"$shown" && grep -q PRESENT_MODE_IMMEDIATE <<<"$shown"
}

as_player() {
  local home; home=$(getent passwd "$PLAYER" | cut -d: -f6)
  # Not root: NVIDIA keeps no shader cache for root. Not sudo: its own terminal would take the game out of a time limit's reach.
  runuser -u "$PLAYER" -- env HOME="$home" PATH="$PATH" DISPLAY="$SCREEN" XDG_RUNTIME_DIR="$HERE/run" VK_DRIVER_FILES="$(icd)" \
    WGPU_BACKEND=vulkan __GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1 "$@"
}

# ---------------------------------------------------------------------------------------------- the games

release() { # release <tag>: the Linux client of a release, checked against its own checksum
  local tag=$1 name=overmatch-$1-x86_64-unknown-linux-gnu
  [[ -x $RELEASES/$tag/overmatch ]] && return
  mkdir -p "$RELEASES/$tag.new"
  curl -fsSL --retry 5 --retry-all-errors --connect-timeout 20 -o "$RELEASES/$name.tar.gz" "$RELEASE_URL/$tag/$name.tar.gz" || die "no download of $tag"
  curl -fsSL --retry 5 --retry-all-errors --connect-timeout 20 -o "$RELEASES/$name.sha256" "$RELEASE_URL/$tag/$name.sha256" || die "no checksum of $tag"
  echo "$(cut -d' ' -f1 "$RELEASES/$name.sha256")  $RELEASES/$name.tar.gz" | sha256sum --check --strict --quiet - || die "$tag is not what its checksum says"
  tar -xzf "$RELEASES/$name.tar.gz" --strip-components=1 -C "$RELEASES/$tag.new" || die "$tag does not unpack"
  mv "$RELEASES/$tag.new" "$RELEASES/$tag"
  echo "release $tag" >"$RELEASES/$tag/BUILD.txt"
  echo "$tag: $(cut -d' ' -f1 "$RELEASES/$name.sha256")"
}

step_games() {
  local file arm tag arms=0
  mkdir -p "$HERE/run"; chown "$PLAYER" "$HERE/run"; chmod 700 "$HERE/run"
  release "$SMOKED"
  for file in "$IN"/client-*.tar.gz; do
    [[ -f $file ]] || continue
    arm=$(basename "$file" .tar.gz); arm=${arm#client-}; arms=$((arms + 1))
    [[ -d $GAMES/$arm ]] && continue
    (cd "$IN" && sha256sum --check --strict --quiet "client-$arm.tar.gz.sha256") || die "client-$arm.tar.gz is not what its checksum says"
    [[ $arms == 1 ]] && for tag in $SOURCES; do release "$tag"; done
    mkdir -p "$GAMES/$arm.new"; tar -xzf "$file" --strip-components=1 -C "$GAMES/$arm.new" || die "client-$arm.tar.gz does not unpack"
    python3 - "$RELEASES" "$GAMES/$arm.new" <<'PY' || die "the assets of $arm are not complete"
"""Put an arm's LFS assets in place out of the releases' files, each found by its sha256."""
import hashlib, os, sys
from pathlib import Path
releases, game = map(Path, sys.argv[1:])
have = {}
for path in releases.glob("*/assets/**/*"):
    if path.is_file():
        have.setdefault(hashlib.sha256(path.read_bytes()).hexdigest(), path)
missing = []
for line in (game / "lfs.sha256").read_text().splitlines():
    digest, name = line[:64], line[66:]
    if digest not in have:
        missing.append(name)
        continue
    (game / name).parent.mkdir(parents=True, exist_ok=True)
    os.link(have[digest], game / name)
print(f"{game.name}: {len((game / 'lfs.sha256').read_text().splitlines()) - len(missing)} assets from the releases")
sys.exit(f"in no release: {missing}" if missing else 0)
PY
    mv "$GAMES/$arm.new" "$GAMES/$arm"; cat "$GAMES/$arm/BUILD.txt"
  done
  du -sh "$RELEASES" "$GAMES" 2>/dev/null
}

# ---------------------------------------------------------------------------------------------- the measurements

fields() { # fields <assets>: the LOW preset's rows as video.ron fields, from the build's own settings.ron
  python3 - "$1" "$MODE" <<'PY'
import re, sys
from pathlib import Path
rows = re.findall(r'\(\((render_scale:.*?)\), Taste\("graphics preset: (\w+) ', (Path(sys.argv[1]) / "ui/settings.ron").read_text(), re.S)
low = " ".join({name: body for body, name in rows}["low"].split())
if sys.argv[2] == "software": # what a processor can draw
    low = re.sub(r"render_scale: \w+", "render_scale: Percent50", low)
    low = re.sub(r"shadow_distance: \w+", "shadow_distance: Off", low)
print(low)
PY
}

check_adapter() { # check_adapter <log> ...: every one of these runs was drawn by the card
  local log line want='name: "[^"]*T4".*device_type: DiscreteGpu.*backend: Vulkan'
  [[ $MODE == software ]] && want='name: "llvmpipe.*backend: Vulkan'
  for log in "$@"; do
    line=$(grep -a -m1 -o 'AdapterInfo {.*}' "$log")
    grep -qE "$want" <<<"$line" || die "$(basename "$log"): not drawn by the card: ${line:-no adapter named; $(grep -a -m1 -iE 'panicked|error' "$log" | cut -c1-200)}"
  done
  echo "drawn by: $line"
}

sampler() { # sampler <dir>: twice a second what the card does, until end_sampler; and once which programs use it
  mkdir -p "$1"
  nvidia-smi --query-gpu=timestamp,utilization.gpu,clocks.gr,clocks.mem,power.draw,temperature.gpu,memory.used,clocks_event_reasons.active \
    --format=csv,noheader,nounits -lms 500 >>"$1/card.csv" 2>&1 &
  SAMPLER=$!
  (sleep 45; { date -u; nvidia-smi pmon -c 1 -s um; nvidia-smi -q -d PIDS; } >"$1/card.txt" 2>&1) &
}
end_sampler() { kill "$SAMPLER" 2>/dev/null; }

# The log of the card's times keeps 120 values of a pass between two samples, half a second apart: at a card's speed that loses
# some of every pass drawn several times a frame, and with them how often it is drawn. So the game is held still for five half
# seconds with a few frames between, in the warm-up: read.py counts in those samples. `runuser` stops itself when its child stops.
pulse() { for _ in 1 2 3 4 5; do pkill -STOP -x overmatch; sleep 0.5; pkill -CONT -x 'overmatch|runuser'; sleep 0.04; done; }

# measure <dir> <game> <name> <width> <height> <warm-up s> <measured s> [VAR=value ...]: one run at LOW in a shown window of that
# size, uncapped. Its frames go to <dir>/<name>.client.jsonl, the card's times to <dir>/gpu/<name>.client.jsonl, and what
# read.py finds of it to <dir>/runs.txt. A run that is no evidence is named in BAD and the next one starts.
BAD="" WHY="" TIMERS=yes
measure() {
  local dir=$1 game=$2 name=$3 width=$4 height=$5 warm=$6 long=$7 pid span=0 wide=0 high=0 end pulsed=""; shift 7
  local cfg=$dir/cfg-$name stream=$dir/$name.client.jsonl log=$dir/$name.log
  mkdir -p "$dir/gpu" "$cfg"
  printf '(\n    version: 1,\n    %s\n    vsync_mode: Off,\n)\n' "$(fields "$game/assets")" >"$cfg/video.ron"
  chown -R "$PLAYER" "$dir"
  as_player env BEVY_ASSET_ROOT="$game" OVERMATCH_CONFIG_DIR="$cfg" OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=visible \
    SPIKE_FRAME_COST="$dir/$name.jsonl" ${TIMERS:+SPIKE_RENDER_COST="$dir/gpu/$name.jsonl"} "$@" "$game/overmatch" --offline >"$log" 2>&1 &
  pid=$! end=$((SECONDS + warm + long + $([[ $MODE == card ]] && echo 120 || echo 400)))
  while ((SECONDS < end)) && kill -0 $pid 2>/dev/null; do
    # Looked at seldom once it runs as asked: the look takes processor time from the game.
    sleep "$([[ "$wide $high" == "$width $height" ]] && ((warm + long - ${span%.*} > 6)) && echo 5 || echo 1)"
    read -r span wide high < <(python3 "$IN/read.py" --span "$stream")
    span=${span:-0}
    ((${span%.*} >= warm + long)) && break
    # The game opens at 1280x720 and holds that once, as it starts; from then on the window is anybody's to size.
    [[ ${span%.*} -ge 2 && "$wide $high" != "$width $height" ]] \
      && DISPLAY=$SCREEN xdotool search --onlyvisible --name Overmatch windowsize "$width" "$height" >/dev/null 2>&1
    [[ -z $pulsed && "$wide $high" == "$width $height" ]] && ((${span%.*} + 3 < warm)) && { pulsed=yes; pulse; }
  done
  pkill -x overmatch; wait $pid 2>/dev/null
  if python3 "$IN/read.py" --check "$stream" "$log" "$width" "$height" "$warm" "$long" "$([[ $MODE == card ]] && echo $((long * 20)) || echo 1)" >"$dir/$name.check" 2>&1 \
    && (check_adapter "$log") >>"$dir/$name.check" 2>&1; then :; else
    [[ -n $BAD ]] || WHY=$(grep -m1 -oE '(NOT VALID|FAILED).*' "$dir/$name.check" | cut -c1-250)
    BAD+=" $name"
  fi
  echo "$name ($*): $(tr '\n' ' ' <"$dir/$name.check" | cut -c1-600)" | tee -a "$dir/runs.txt"
  sleep 3
}

judge() { [[ -z $BAD ]] || die "no evidence:$BAD; the first: $WHY"; }

# Thirty tanks moving and firing at LOW, at a player's 1080p (3D pass 1440x810) and at the harness's size (3D pass 1920x1080),
# forwards and back, once without the card's timers, whose own price that shows. Last, the harness's offscreen mode, only to
# learn whether its loop outruns the card (see the top); it cannot fail the step.
step_smoke() {
  local game=$RELEASES/$SMOKED dir=$OUT/smoke before
  [[ -n $(fields "$game/assets") ]] || die "no LOW preset in $game/assets"
  if [[ $MODE == software ]]; then
    measure "$dir" "$game" tanks-360-1 640 360 20 30 OVERMATCH_PROBE_TANKS=3
    judge; return
  fi
  sampler "$dir"
  measure "$dir" "$game" cold 2560 1440 30 10 OVERMATCH_BATTLE=1
  BAD=""
  measure "$dir" "$game" battle-1080-1 1920 1080 30 30 OVERMATCH_BATTLE=1
  measure "$dir" "$game" battle-1440-1 2560 1440 30 30 OVERMATCH_BATTLE=1
  TIMERS=""
  measure "$dir" "$game" untimed-1440 2560 1440 30 30 OVERMATCH_BATTLE=1
  TIMERS=yes
  measure "$dir" "$game" battle-1440-2 2560 1440 30 30 OVERMATCH_BATTLE=1
  measure "$dir" "$game" battle-1080-2 1920 1080 30 30 OVERMATCH_BATTLE=1
  before=$BAD
  measure "$dir" "$game" offscreen 2560 1440 30 10 OVERMATCH_BATTLE=1 OVERMATCH_WINDOW=offscreen
  BAD=$before
  end_sampler
  judge
}

# picture <dir> <name> <game> [VAR=value ...]: <name>*.png and .jpg of that scene at LOW, looked at: neither black nor even
picture() {
  local dir=$1 name=$2 game=$3 status at="15.0, 25.0" size="1920, 1080"; shift 3
  mkdir -p "$dir/cfg"
  printf '(\n    version: 1,\n    %s\n    vsync_mode: Off,\n)\n' "$(fields "$game/assets")" >"$dir/cfg/video.ron"
  # Two, as the game ends 3 s after the last whether or not it is on disk yet; one is enough.
  [[ $MODE == software ]] && at="1.5, 14.0" size="640, 360"
  printf '(frames: (out: "%s/%s.png", at: [%s], size: (%s), scale_factor: 1.0))\n' "$dir" "$name" "$at" "$size" >"$dir/$name.ron"
  chown -R "$PLAYER" "$dir"
  as_player env BEVY_ASSET_ROOT="$game" OVERMATCH_CONFIG_DIR="$dir/cfg" OVERMATCH_UNATTENDED=1 OVERMATCH_CAPTURE="$dir/$name.ron" "$@" \
    timeout -k 10 560 "$game/overmatch" --offline >"$dir/$name.log" 2>&1
  status=$?
  (check_adapter "$dir/$name.log") || return 1
  python3 - "$dir" "$name" <<'PY' || { echo "$name: the picture is missing or black (game's exit $status)"; return 1; }
import sys
from pathlib import Path
from PIL import Image, ImageStat
found = sorted(Path(sys.argv[1]).glob(sys.argv[2] + "*.png"))
if not found:
    sys.exit("no picture")
picture = Image.open(found[0]).convert("RGB")
grey = ImageStat.Stat(picture.convert("L"))
colours = len(picture.resize((480, 270)).getcolors(1 << 20))
print(f"{found[0].name}: {picture.size}, brightness {grey.mean[0]:.1f} of 255, spread {grey.stddev[0]:.1f}, {colours} colours")
picture.save(found[0].with_suffix(".jpg"), quality=88)
sys.exit(0 if grey.mean[0] > 8 and grey.stddev[0] > 8 and colours > 500 else "too even or too dark to be the battle")
PY
}

step_picture() {
  local scene=OVERMATCH_BATTLE=1; [[ $MODE == software ]] && scene=OVERMATCH_PROBE_TANKS=3
  picture "$OUT/picture" battle "$RELEASES/$SMOKED" "$scene" || die "no picture of the battle; see the log"
}

# The planned contact shade (park/contact-price, 02d2e654a): one build that switches its readers every 2 s (off, ground, ground
# and tanks, all) and logs the arm; p as planned, a with cut A. The scenes, runs and lengths of tmp/contact-price/run.sh.
step_contact() {
  local game=$GAMES/contact-price scene vars n
  [[ -d $game ]] || skip "no client-contact-price.tar.gz"
  (($(minutes_left) >= 12)) || skip "$(minutes_left) min left"
  if [[ $MODE == software ]]; then
    measure "$OUT/contact/crowd" "$game" p1 640 360 20 60 OVERMATCH_PROBE_TANKS=3
    measure "$OUT/contact/close" "$game" a1 640 360 20 60 OVERMATCH_PROBE_TANKS=3 OVERMATCH_START=10,36,0 OVERMATCH_CONTACT_CUT_A=1
    judge; return
  fi
  sampler "$OUT/contact"
  measure "$OUT/cold" "$game" contact-p 2560 1440 8 20 OVERMATCH_PROBE_TANKS=30 # fills the driver's shader cache
  measure "$OUT/cold" "$game" contact-a 2560 1440 8 20 OVERMATCH_PROBE_TANKS=30 OVERMATCH_CONTACT_CUT_A=1
  BAD=""
  for scene in crowd close; do
    (($(minutes_left) >= 7)) || { echo "$scene left out: $(minutes_left) min left"; continue; }
    vars=(OVERMATCH_PROBE_TANKS=30); [[ $scene == close ]] && vars=(OVERMATCH_PROBE_TANKS=10 "OVERMATCH_START=10,36,0")
    for n in p1 a1 a2 p2 p3 a3; do
      if [[ $n == a* ]]; then measure "$OUT/contact/$scene" "$game" $n 2560 1440 8 40 "${vars[@]}" OVERMATCH_CONTACT_CUT_A=1
      else measure "$OUT/contact/$scene" "$game" $n 2560 1440 8 40 "${vars[@]}"; fi
    done
  done
  end_sampler
  judge
}

# pair <dir> <before> <after> <width> <height> <warm-up> <measured> [VAR=value ...]: two builds, before, after, after, before
pair() {
  local dir=$1 before=$2 after=$3 n side size=("${@:4:4}"); shift 7
  for n in before-1 after-1 after-2 before-2; do
    [[ $n == before* ]] && side=$before || side=$after
    measure "$dir" "$GAMES/$side" $n "${size[@]}" "$@"
  done
}

cold() { # cold <build> ...: one short run of each build, so that no measured one compiles its shaders
  local build
  for build in "$@"; do measure "$OUT/cold" "$GAMES/$build" "$build" 2560 1440 8 10 OVERMATCH_PROBE_TANKS=10; done
  BAD=""
}

# The road wheels' swing arms (#508): c3c9a35ff against bd107c5cf, thirty moving tanks (tmp/orchestrator/driving/armcost).
step_arms() {
  [[ -d $GAMES/cost-before && -d $GAMES/cost-after ]] || skip "no client-cost-before and client-cost-after"
  [[ $MODE == software ]] && { pair "$OUT/arms/battle" cost-before cost-after 640 360 20 15 OVERMATCH_PROBE_TANKS=3; judge; return; }
  (($(minutes_left) >= 10)) || skip "$(minutes_left) min left"
  sampler "$OUT/arms"
  cold cost-before cost-after
  pair "$OUT/arms/battle" cost-before cost-after 2560 1440 30 30 OVERMATCH_BATTLE=1
  end_sampler
  judge
}

# The new tank surfaces, first step (#222): f2320e3a5 against 233a4b47a, whose game is dist/surface1b's.
step_paint() {
  [[ -d $GAMES/paint-before && -d $GAMES/paint-after ]] || skip "no client-paint-before and client-paint-after"
  [[ $MODE == software ]] && { pair "$OUT/paint/close" paint-before paint-after 640 360 20 15 OVERMATCH_PROBE_TANKS=3; judge; return; }
  (($(minutes_left) >= 8)) || skip "$(minutes_left) min left"
  sampler "$OUT/paint"
  cold paint-before paint-after
  pair "$OUT/paint/close" paint-before paint-after 2560 1440 10 30 OVERMATCH_PROBE_TANKS=10 OVERMATCH_START=10,36,0
  (($(minutes_left) >= 6)) && pair "$OUT/paint/crowd" paint-before paint-after 2560 1440 10 30 OVERMATCH_PROBE_TANKS=30
  end_sampler
  judge
}

# The own barrel in the gunner's sight (#551): what its soft edge costs, and what the tank itself does. One build (4bdea60fa:
# the release smoked with the blur that will ship, a name for each of its passes, and a probe that holds the sight open) in four
# arms: on (soft, as it will ship), whole (soft, the first two passes in one, the old way), sharp (drawn, no blur), hidden (own
# tank not drawn). For the first tank also narrow: `on` in a window of 1252x1080, which shows the same glass without the sides
# hidden beside it. A player's 1080p, which LOW promises (3D pass 1440x810). The same place for both tanks; the pictures come
# last, so that they can cost no timing.
step_barrel() {
  local game=$GAMES/barrel dir=$OUT/barrel tank n vars
  [[ -d $game ]] || skip "no client-barrel.tar.gz"
  if [[ $MODE == software ]]; then
    for n in on-1 whole-1 sharp-1 hidden-1; do
      measure "$dir/tiger" "$game" $n 640 360 20 15 OVERMATCH_PROBE_TANKS=3 OVERMATCH_PROBE_BARREL=${n%-*}
      picture "$dir/pictures" "tiger-${n%-*}" "$game" OVERMATCH_PROBE_TANKS=3 OVERMATCH_PROBE_BARREL=${n%-*} || BAD+=" picture-$n"
    done
    measure "$dir/tiger" "$game" narrow-1 418 360 20 15 OVERMATCH_PROBE_TANKS=3 OVERMATCH_PROBE_BARREL=on
    measure "$dir/t34" "$game" on-1 640 360 20 15 OVERMATCH_PROBE_TANKS=3 OVERMATCH_PROBE_SECOND=1 OVERMATCH_PROBE_BARREL=on
    picture "$dir/pictures" t34-on "$game" OVERMATCH_PROBE_TANKS=3 OVERMATCH_PROBE_SECOND=1 OVERMATCH_PROBE_BARREL=on || BAD+=" picture-t34"
    judge; return
  fi
  (($(minutes_left) >= 8)) || skip "$(minutes_left) min left"
  sampler "$dir"
  measure "$OUT/cold" "$game" barrel 1920 1080 8 10 OVERMATCH_PROBE_TANKS=10 OVERMATCH_PROBE_BARREL=on
  BAD=""
  for tank in tiger t34; do
    (($(minutes_left) >= 7)) || { echo "$tank left out: $(minutes_left) min left"; continue; }
    vars=(OVERMATCH_PROBE_TANKS=10); [[ $tank == t34 ]] && vars+=(OVERMATCH_PROBE_SECOND=1)
    for n in on-1 narrow-1 sharp-1 hidden-1 hidden-2 sharp-2 narrow-2 on-2 whole-1; do
      if [[ $n != narrow-* ]]; then measure "$dir/$tank" "$game" $n 1920 1080 10 20 "${vars[@]}" OVERMATCH_PROBE_BARREL=${n%-*}
      elif [[ $tank == tiger ]]; then measure "$dir/$tank" "$game" $n 1252 1080 10 20 "${vars[@]}" OVERMATCH_PROBE_BARREL=on; fi
    done
  done
  end_sampler
  picture "$dir/pictures" tiger-on "$game" OVERMATCH_PROBE_TANKS=10 OVERMATCH_PROBE_BARREL=on || BAD+=" picture-tiger"
  picture "$dir/pictures" t34-on "$game" OVERMATCH_PROBE_TANKS=10 OVERMATCH_PROBE_SECOND=1 OVERMATCH_PROBE_BARREL=on || BAD+=" picture-t34"
  judge
}

# The clouds of guns and bursts, timed in a browser: the step is its author's own file.
[[ -f $IN/effects.sh ]] && source "$IN/effects.sh"

[[ $EUID == 0 ]] || { echo "machine.sh runs as root" >&2; exit 2; }
case ${1:-} in
  install) install_units "${2:-card}" ;;
  guard) guard ;;
  visit) visit ;;
  step)
    # Every step needs the screen but the ones that make it; a unit started anew finds it gone after a real reboot.
    case $2 in packages | driver | tune | screen | games) ;; *) systemctl is-active --quiet cloud-frames-x.service || (step_screen) || die "no screen" ;; esac
    "step_$2" ;;
  *) sed -n '2,20p' "$0"; exit 2 ;;
esac
