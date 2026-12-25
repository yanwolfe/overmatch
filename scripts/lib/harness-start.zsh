# Admission of scripted clients (zsh).
# No count of time here: a client that does not get in ends itself, harness::WATCHDOG_SLACK after
# its warm-up, however long a cold shader cache made that.
# Handle failure explicitly: zsh errexit inside a function can skip an EXIT trap.

# Lanes are given in connect order: hold the second client until the server logs the first.
# Arguments: server log, first client's PID/log.
await_first_connection() {
  local server_log="$1" first_pid="$2" first_log="$3"
  until grep -q 'client connected' "$server_log" 2>/dev/null; do
    if ! kill -0 "$first_pid" 2>/dev/null; then
      echo "first client exited before it connected; see $first_log" >&2
      return 1
    fi
    sleep 0.2
  done
}

# Cohort admission. The start file releases script clocks, never the Battle.
# Arguments: start file, primary PID/log, optional second PID/log.
await_harness_slots() {
  local ready="$1" first_pid="$2" first_log="$3" second_pid="${4:-}" second_log="${5:-}"
  while true; do
    if ! kill -0 "$first_pid" 2>/dev/null; then
      echo "primary client exited before admission; see $first_log" >&2
      return 1
    fi
    if [[ -n "$second_pid" ]] && ! kill -0 "$second_pid" 2>/dev/null; then
      echo "second client exited before admission; see $second_log" >&2
      return 1
    fi
    if grep -q 'harness: input slot' "$first_log" 2>/dev/null &&
       { [[ -z "$second_pid" ]] || grep -q 'harness: input slot' "$second_log" 2>/dev/null; }; then
      touch "$ready" || return 1
      return 0
    fi
    sleep 0.2
  done
}
