"""Project only the three literal model-family selectors for static source audits.

This is not a Slang preprocessor. External specialization directives remain
intact, and Slang itself handles them during actual compilation.
"""
import re
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from shared_sources import read_source as expanded_source

VARIANTS = {
    'md3': (0, 0, 0), 'md3_encoded': (0, 1, 0), 'md3_glass': (0, 0, 1),
    'ghoul2_skin': (1, 0, 0), 'ghoul2_skin_encoded': (1, 1, 0),
    'ghoul2_skin_glass': (1, 0, 1),
}
FLAGS = ('DJK_MODEL_SKINNED', 'DJK_MODEL_ENCODED', 'DJK_MODEL_GLASS')


def project(text, stem):
    if stem not in VARIANTS:
        return text
    values = dict(zip(FLAGS, VARIANTS[stem]))
    seen = set()
    stack = []
    active = True
    out = []
    for line in text.splitlines(keepends=True):
        directive = line.strip()
        define = re.fullmatch(r'#define (DJK_MODEL_\w+) ([01])', directive)
        if define:
            name, value = define.groups()
            if stack or name in seen or name not in values or int(value) != values[name]:
                raise ValueError(f'{stem}: invalid family selector {directive}')
            seen.add(name)
            continue
        branch = re.fullmatch(r'#if (!?)(DJK_MODEL_\w+)', directive)
        if branch:
            negated, name = branch.groups()
            if name not in seen:
                raise ValueError(f'{stem}: selector not declared: {name}')
            enabled = bool(values[name]) != bool(negated)
            stack.append((True, active, enabled, False))
            active = active and enabled
            continue
        if re.match(r'#(?:if|ifdef|ifndef)\b', directive):
            if 'DJK_MODEL_' in directive:
                raise ValueError(f'{stem}: unsupported structural condition {directive}')
            stack.append((False, active, True, False))
        elif directive in ('#else', '#endif') or directive.startswith('#elif '):
            if not stack:
                raise ValueError(f'{stem}: unmatched {directive}')
            structural, parent, enabled, had_else = stack[-1]
            if structural:
                if directive == '#endif':
                    stack.pop()
                    active = parent
                elif directive == '#else' and not had_else:
                    stack[-1] = (True, parent, enabled, True)
                    active = parent and not enabled
                else:
                    raise ValueError(f'{stem}: unsupported structural {directive}')
                continue
            if directive == '#endif':
                stack.pop()
                active = parent
        if active:
            out.append(line)
    if stack or seen != set(FLAGS):
        raise ValueError(f'{stem}: incomplete structural directives')
    return ''.join(out)


def read_source(path):
    return project(expanded_source(path), Path(path).stem)
