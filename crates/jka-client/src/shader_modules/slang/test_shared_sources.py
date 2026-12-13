"""Standard-library source tests. No Slang SDK or GPU required."""
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
from shared_sources import ROOT, expand


class SharedSources(unittest.TestCase):
    def test_nested_and_crlf(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            shared = root / 'djk_shared'; shared.mkdir()
            (shared / 'leaf.slang').write_bytes(b'float leaf;\n')
            (shared / 'module.slang').write_bytes(b'float head;\n#include "leaf.slang"\n')
            p = root / 'shader.slang'
            p.write_bytes(b'#include "real_compat.slang"\r\n#include "djk_shared/module.slang"\r\nfloat tail;\r\n')
            self.assertEqual(expand(p), b'#include "real_compat.slang"\r\nfloat head;\r\nfloat leaf;\r\nfloat tail;\r\n')

    def test_bad_include_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            shared = root / 'djk_shared'; shared.mkdir()
            p = root / 'shader.slang'
            for text in (b'#include "djk_shared/../outside.slang"\n', b'#include "djk_shared/a.slang"'):
                p.write_bytes(text)
                with self.assertRaises(ValueError): expand(p)
            p.write_bytes(b'#include "djk_shared/a.slang"\n')
            with self.assertRaises(FileNotFoundError): expand(p)
            (shared/'a.slang').write_bytes(b'#include "b.slang"\n')
            (shared/'b.slang').write_bytes(b'#include "a.slang"\n')
            with self.assertRaises(ValueError): expand(p)
            (shared/'b.slang').write_bytes(b'#include "../outside.slang"\n')
            with self.assertRaises(ValueError): expand(p)

    def test_water_candidate_aliases(self):
        # This is a source fact for the offline snapshots, not a new runtime key policy.
        folder = ROOT / 'water/composed'
        for kind in ('adaptive', 'fast'):
            for ssr in (0,1):
                a = expand(folder / f'native_{kind}_lights0_ssr{ssr}.slang')
                b = expand(folder / f'native_{kind}_lights1_ssr{ssr}.slang')
                self.assertEqual(a,b)
            self.assertNotEqual(expand(folder / f'native_{kind}_lights0_ssr0.slang'),
                                expand(folder / f'native_{kind}_lights0_ssr1.slang'))

    def test_migration_inventory_if_present(self):
        # Baseline is a migration artifact, not a restriction on future shader edits.
        override = os.environ.get('DJK_SLANG_MIGRATION_BASELINE')
        baseline = Path(override) if override else ROOT.parents[4] / 'expanded_baseline.json'
        if override and not baseline.is_file(): self.fail('Explicit migration baseline not found: '+str(baseline))
        if not baseline.exists(): self.skipTest('migration inventory not installed')
        rows = json.loads(baseline.read_text(encoding='utf-8'))
        for row in rows:
            data = expand(ROOT / row['path'])
            self.assertIn(hashlib.sha256(data.replace(b'\r\n',b'\n')).hexdigest(),
                          (row['sha256_lf'], row['sha256']), row['path'])

if __name__ == '__main__': unittest.main()
