"""Unit tests for build-time surface profile selection (no SDK required)."""
import tempfile
import unittest
from pathlib import Path
from bsp_surface_source import expand_surface, route_flags, render

class SurfaceProfiles(unittest.TestCase):
    def test_profiles(self):
        for mode in ('public','private'):
            for route in ('full_encoded','full_lean','rt_lean_scalar','rt_lean_glass','full_generated_basic','full_generated_enhanced'):
                flags = route_flags(Path(f'{route}_{mode}.slang'))
                self.assertEqual(flags['explicit_lightmap'], flags['enhanced'] or not route.startswith('full_generated'))
    def test_selected_hook_and_nested_branch(self):
        body = b'// @djk-if enhanced\nE\n// @djk-if private\n// @djk-private-before-sun\n// @djk-endif\n// @djk-else\nL\n// @djk-endif\n'
        with tempfile.TemporaryDirectory() as d:
            hook=Path(d)/'hook.slang';hook.write_bytes(b'P\n')
            for route,want in [('full_encoded_public',b'E\n'),('full_encoded_private',b'E\nP\n'),('full_lean_private',b'L\n')]:
                self.assertEqual(render(body,route_flags(Path(route+'.slang')),hook),want)
    def test_rejects_malformed(self):
        flags=route_flags(Path('full_lean_public.slang'))
        for b in (b'// @djk-if unknown\nX\n// @djk-endif\n',b'// @djk-else\n',b'// @djk-if lean\nX\n',b'// @djk-if lean\nX\n// @djk-else\nY\n// @djk-else\nZ\n// @djk-endif\n'):
            with self.assertRaises(ValueError):render(b,flags,Path('missing'))
    def test_unchanged_template(self):
        raw=b'float foo;\r\n';self.assertEqual(expand_surface(raw,Path('any.slang')),raw)

if __name__=='__main__': unittest.main()
