# Sourced, never run: where a running client's frame stream (`SPIKE_FRAME_COST`, src/frame_cost.rs)
# stands on its own clock. The one reader every runner here polls with.

# The whitespace is optional so that a writer that spaces its keys is still read.
FRAME_STREAM_T='.*"t"[[:space:]]*:[[:space:]]*\([0-9.eE+-]*\).*'

# The first `t` in stream <file>. The stream opens with a `meta` row that has none, so this is not
# line 1's. Prints nothing, and succeeds, while no row carries a time.
frame_stream_start() {
  [[ -f "$1" ]] || return 0
  sed -n "/$FRAME_STREAM_T/{s//\1/p;q;}" "$1"
}

# The seconds stream <file> covers so far. Prints nothing, and succeeds, until its last line carries
# a time; a last line still being written reads as nothing or as an earlier second.
frame_stream_span() {
  local first last
  first="$(frame_stream_start "$1")"
  [[ -n "$first" ]] || return 0
  last="$(tail -n1 "$1" | sed -n "s/$FRAME_STREAM_T/\1/p")"
  [[ -z "$last" ]] || print -r -- $(( last - first ))
}
