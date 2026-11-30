"""Checked timing metadata shared by the game's capture readers."""
import math


def positive(value, field):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value <= 0:
        raise ValueError(f"trace meta must carry positive {field}")
    return value


def tick_seconds(meta):
    """Refuse absent or malformed metadata before converting any tick."""
    try:
        return 1 / positive(meta.get("tick_hz"), "tick_hz")
    except (AttributeError, ValueError) as error:
        raise RuntimeError("trace meta must carry positive tick_hz") from error


def trace_step(rows):
    return tick_seconds(next((row for row in rows if row.get("k") == "meta"), None))
