"""Checked timing metadata shared by the game's capture readers."""
import argparse
import math


def positive(value, field, *, where="", error=ValueError):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value <= 0:
        raise error(f"{where}{field} must be finite and positive")
    return value


def tick_seconds(meta, where, *, error=RuntimeError):
    """Refuse absent or malformed metadata before converting any tick. `where` names the trace."""
    return 1 / positive(meta.get("tick_hz") if isinstance(meta, dict) else None,
                        "tick_hz", where=f"{where}: ", error=error)


def trace_step(rows, where):
    return tick_seconds(next((row for row in rows if row.get("k") == "meta"), None), where)


def fixed_step(meta, path):
    if meta is None:
        raise ValueError(f"{path}: no meta row")
    return positive(meta.get("fixed_dt"), "fixed_dt", where=f"{path}: ")


def duration_ticks(seconds, meta):
    """First sample at or after a duration in a validated fixed-step capture."""
    return math.ceil(seconds / meta["fixed_dt"])


def positive_seconds(text):
    """Argparse's finite positive duration, in seconds."""
    try:
        return positive(float(text), "seconds")
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error
