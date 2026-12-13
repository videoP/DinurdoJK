"""Offline equivalent of bsp_surface_codegen.rs. No Slang compiler involved."""
from pathlib import Path

MARKER = b'#include "djk_surface/bsp_surface_family.slang"'
HOOK = b'// @djk-private-before-sun'
ROOT = Path(__file__).resolve().parent


def route_flags(path):
    stem = path.stem
    private = stem.endswith('_private')
    if not private and not stem.endswith('_public'):
        raise ValueError(f'unknown surface template {stem}')
    name = stem.rsplit('_', 1)[0]
    routes = {
        'full_enhanced': (1, 1, 0, 1), 'rt_enhanced_glass': (1, 1, 0, 1),
        'rt_enhanced_scalar': (1, 1, 0, 1), 'full_encoded': (1, 0, 0, 1),
        'full_lean': (0, 0, 0, 1), 'rt_lean_glass': (0, 0, 0, 0),
        'rt_lean_scalar': (0, 0, 0, 0), 'full_generated_basic': (0, 0, 1, 0),
        'full_generated_enhanced': (0, 0, 1, 0),
    }
    if name not in routes: raise ValueError(f'unknown surface route {name}')
    enhanced, ocean, generated, explicit = routes[name]
    return dict(enhanced=bool(enhanced), lean=not enhanced, ocean=bool(ocean),
                generated=bool(generated), explicit_lightmap=bool(explicit),
                private=private, public_gi_debug=not private and not generated,
                cached_gi=not generated)


def render(module, flags, hook):
    stack = []
    active = True
    out = []
    hooks = 0
    for line in module.replace(b'\r\n', b'\n').splitlines(keepends=True):
        directive = line.rstrip(b'\r\n')
        if directive.startswith(b'// @djk-if '):
            flag = directive[len(b'// @djk-if '):].decode('ascii')
            if flag not in flags: raise ValueError(f'unknown surface selector {flag}')
            stack.append((active, flags[flag], False))
            active = active and flags[flag]
        elif directive == b'// @djk-else':
            if not stack or stack[-1][2]: raise ValueError('invalid surface else')
            parent, selected, _ = stack[-1]
            stack[-1] = parent, selected, True
            active = parent and not selected
        elif directive == b'// @djk-endif':
            if not stack: raise ValueError('unmatched surface endif')
            active = stack.pop()[0]
        elif directive == HOOK:
            if active:
                if not flags['private'] or not flags['enhanced']: raise ValueError('invalid private hook route')
                body = hook.read_bytes().replace(b'\r\n', b'\n')
                if not body.endswith(b'\n') or b'@djk-' in body or b'#' in body:
                    raise ValueError('invalid private surface hook')
                out.append(body); hooks += 1
        elif directive.lstrip().startswith((b'// @djk-', b'#')):
            raise ValueError(f'unknown surface directive {directive!r}')
        elif active:
            out.append(line)
    result = b''.join(out)
    if stack or hooks != int(flags['private'] and flags['enhanced']) or not result.endswith(b'\n'):
        raise ValueError('invalid surface module or hook count')
    return result


RELIGHT_MARKER = b'#include "djk_relight/bsp_light_surface_family.slang"'


def relight_sections(path):
    sections = {}; name = None; body = []
    for line in path.read_bytes().replace(b'\r\n', b'\n').splitlines(keepends=True):
        directive = line.rstrip(b'\n')
        if directive.startswith(b'// @djk-section '):
            new = directive[len(b'// @djk-section '):]
            if name is not None or not new or not all(c in b'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_' for c in new) or new in sections:
                raise ValueError('invalid private relight section')
            name = new; body = []
        elif directive == b'// @djk-endsection':
            if name is None: raise ValueError('unmatched relight section end')
            sections[name] = b''.join(body); name = None
        elif directive.lstrip().startswith((b'// @djk-', b'#')):
            raise ValueError('unexpected private relight directive')
        elif name is not None: body.append(line)
        elif directive.strip() and not directive.lstrip().startswith(b'//'):
            raise ValueError('private relight source outside section')
    if name is not None: raise ValueError('unterminated private relight section')
    return sections


def render_relight(module, private, policy):
    sections = relight_sections(policy) if private else {}
    state = 0; out = []
    for line in module.replace(b'\r\n', b'\n').splitlines(keepends=True):
        directive = line.rstrip(b'\n')
        if directive.startswith(b'// @djk-relight-private '):
            if state != 0: raise ValueError('nested relight policy')
            if private:
                name = directive[len(b'// @djk-relight-private '):]
                if name not in sections: raise ValueError('missing private relight policy')
                out.append(sections.pop(name))
            state = 1
        elif directive == b'// @djk-relight-public':
            if state != 1: raise ValueError('unexpected public relight alternative')
            state = 2
        elif directive == b'// @djk-relight-end':
            if state != 2: raise ValueError('unexpected relight end')
            state = 0
        elif state == 1 or directive.lstrip().startswith((b'// @djk-', b'#')):
            raise ValueError('unexpected relight directive or source')
        elif state == 0 or not private: out.append(line)
    result = b''.join(out)
    if state or sections or not result.endswith(b'\n'): raise ValueError('invalid or unused relight policy')
    return result


def expand_surface(raw, path):
    surface = b'djk_surface/' in raw; relight = b'djk_relight/' in raw
    if not surface and not relight: return raw
    flags = route_flags(path)
    folder = ROOT / 'bsp' if flags['private'] else path.parent
    shared = folder / 'djk_shared'
    hook = path.parent / 'djk_shared/djk_surface_private_before_sun.slang'
    rendered = render((shared/'bsp_surface_family.slang').read_bytes(), flags, hook) if surface else b''
    lighting = render_relight((shared/'bsp_light_surface_family.slang').read_bytes(), flags['private'], hook.with_name('ninja_relight_policy.slang')) if relight else b''
    out = []; slots = relight_slots = 0
    for line in raw.splitlines(keepends=True):
        if line.rstrip(b'\r\n') == MARKER and line.endswith(b'\n'):
            slots += 1; out.append(rendered.replace(b'\n', b'\r\n') if line.endswith(b'\r\n') else rendered)
        elif line.rstrip(b'\r\n') == RELIGHT_MARKER and line.endswith(b'\n'):
            relight_slots += 1; out.append(lighting.replace(b'\n', b'\r\n') if line.endswith(b'\r\n') else lighting)
        elif b'djk_surface/' in line or b'djk_relight/' in line: raise ValueError('malformed BSP family include')
        else: out.append(line)
    if slots != int(surface) or relight_slots != int(relight): raise ValueError('expected exactly one slot per BSP family')
    return b''.join(out)
