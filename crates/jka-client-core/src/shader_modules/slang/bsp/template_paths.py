"""Locate BSP Slang templates. The `_private` compositions are Fluid Ninja derived
and live in the private DinurdoJK-ninja repository, never in this one."""
from pathlib import Path

HERE = Path(__file__).resolve().parent
PRIVATE = HERE.parents[6] / 'DinurdoJK-ninja' / 'src' / 'slang' / 'bsp'


def slang(name):
    return (PRIVATE if '_private' in str(name) else HERE) / name
