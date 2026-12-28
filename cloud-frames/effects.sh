# effects.sh: the effects page's part of the visit, sourced by machine.sh. In STEPS: "effects 600 may".
# It needs in/effects.py and in/effects.html (24 MB, delivered) and fetches the browser (about 120 MB).
# The runner finds a way to the card by itself and writes it to ways.txt. The page draws gun smoke and shell bursts as the game would and times them with the card's own timer; nothing of the game runs.

step_effects() {
  local dir=$OUT/effects deb=$HERE/chrome.deb soft=0
  mkdir -p "$dir"
  if ! command -v google-chrome-stable >/dev/null; then
    curl -fsSL --retry 5 --retry-all-errors --connect-timeout 20 -o "$deb" https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb || die "no download of the browser"
    sha256sum "$deb"
    apt install -y -q --no-install-recommends "$deb" || die "the browser did not install"
  fi
  google-chrome-stable --version | tee "$dir/browser.txt"
  # The rehearsal has no card: software draws one small picture, two samples; only the way through is tried.
  [[ $MODE == software ]] && soft=1
  chown -R "$PLAYER" "$dir"
  # Full, then LOW, then what half-size volumes alone would save: should time run out, the least is lost.
  as_player env SOFT="$soft" LIMIT=150 TOTAL=480 python3 "$IN/effects.py" "$IN/effects.html" "$dir" \
    "full=" "low=vhalf=1&div=3&steps=10" "half=vhalf=1" || die "an arm brought no numbers; see $dir"
}
