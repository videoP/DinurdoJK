"""Regenerate the BSP sky sources (sky brush, box face and cloud entries,
vertex and fragment) from the current WGSL. They reach no Fluid Ninja code, so public and private builds
share them. Offline authoring utility, not a runtime dependency.
"""
from pathlib import Path
from regenerate_full_sources import compose
from translate_bsp_source import translate

HERE = Path(__file__).resolve().parent
FACES = ('rt', 'bk', 'lf', 'ft', 'up', 'dn')
ENTRIES = (['fs_sky', 'fs_sky_outer', 'fs_sky_cloud', 'vs_sky', 'vs_sky_legacy', 'vs_sky_cloud']
           + [f'{stage}_sky_box_{face}' for stage in ('fs', 'vs') for face in FACES])

if __name__ == '__main__':
    for family in ('enhanced', 'lean'):
        source = compose(HERE.parents[2], None, family, 'public')
        text, _ = translate(source, ENTRIES, f'sky_{family}.wgsl')
        (HERE / f'sky_{family}.slang').write_text(text, newline='\n')
        print(f'sky_{family}.slang', len(text.splitlines()), 'lines')
