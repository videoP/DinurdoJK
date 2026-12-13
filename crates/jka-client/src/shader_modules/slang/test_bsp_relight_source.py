"""Test policy selection and private/public include boundaries without SDK."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import shared_sources
from bsp_surface_source import render_relight

class RelightProfiles(unittest.TestCase):
    def test_policy(self):
        m = b'A\n// @djk-relight-private setup\n// @djk-relight-public\nB\n// @djk-relight-end\nC\n'
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)/'policy.slang'
            p.write_bytes(b'// @djk-section setup\nP\n// @djk-endsection\n')
            self.assertEqual(render_relight(m, True, p), b'A\nP\nC\n')
            self.assertEqual(render_relight(m, False, p.with_name('absent')), b'A\nB\nC\n')
            for bad in (b'', b'// @djk-section setup\nX\n', b'// @djk-section other\nX\n// @djk-endsection\n', b'// @djk-section setup\nX\n// @djk-endsection\n// @djk-section other\nX\n// @djk-endsection\n'):
                p.write_bytes(bad)
                with self.assertRaises(ValueError): render_relight(m, True, p)
            p.write_bytes(b'// @djk-section setup\n// @djk-endsection\n')
            self.assertEqual(render_relight(m, True, p), b'A\nC\n')
    def test_namespace(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d);public=root/'bsp/djk_shared';local=root/'private/djk_shared';public.mkdir(parents=True);local.mkdir(parents=True)
            (public/'module.slang').write_bytes(b'#include "leaf.slang"\n')
            (public/'leaf.slang').write_bytes(b'public_leaf;\n')
            (local/'leaf.slang').write_bytes(b'private_leaf;\n')
            source=b'#include "djk_public/module.slang"\r\n#include "djk_shared/leaf.slang"\r\n'
            p=local.parent/'full_fast_private.slang';p.write_bytes(source)
            with patch.object(shared_sources,'ROOT',root):
                self.assertEqual(shared_sources.expand(p),b'public_leaf;\r\nprivate_leaf;\r\n')
                q=local.parent/'full_fast_public.slang';q.write_bytes(source)
                with self.assertRaises(ValueError):shared_sources.expand(q)
                p.write_bytes(b'#include "djk_public/../leaf.slang"\n')
                with self.assertRaises(ValueError):shared_sources.expand(p)
                p.write_bytes(b'#include "djk_public/module.slang"\n');(public/'leaf.slang').write_bytes(b'#include "module.slang"\n')
                with self.assertRaises(ValueError):shared_sources.expand(p)

if __name__=='__main__':unittest.main()
