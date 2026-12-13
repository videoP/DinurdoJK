"""Exercise request identity and evidence reuse with simulated tool results.

No Slang, SPIR-V validator or GPU is exercised by these orchestration tests.
"""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location('water_compile_ports', Path(__file__).with_name('compile_ports.py'))
PORTS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PORTS)


def entry(name, source='a.slang', stage='fragment', flags=()):
    return {'id': name, 'status': 'ported', 'slang_source': source,
            'slang_entry': 'main', 'stage': stage,
            'targets': {t: {'arguments': ['-entry', 'main', '-target', t,
                        '-reflection-json', '<entry>.reflection.json', *flags]}
                        for t in ('spirv', 'dxil')}}


class ReuseTest(unittest.TestCase):
    def test_exact_identity(self):
        a = entry('a')
        self.assertEqual(PORTS.invocation_key(a, 'spirv'), PORTS.invocation_key(entry('b'), 'spirv'))
        for b in (entry('b', source='b.slang'), entry('b', stage='vertex'),
                  entry('b', flags=('-DTEST=1',))):
            self.assertNotEqual(PORTS.invocation_key(a, 'spirv'), PORTS.invocation_key(b, 'spirv'))
        self.assertNotEqual(PORTS.invocation_key(a, 'spirv'), PORTS.invocation_key(a, 'dxil'))

    def run_fixture(self, fail_validation=False, no_reuse=False, no_reflection=False):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / 'port.json').write_text(json.dumps({'entries': [entry('a'), entry('b')]}))
            calls = []
            def fake_run(cmd, log):
                args = [str(x) for x in cmd]
                log.write_text('2026.8')
                if args[0] == 'slang' and '-o' in args:
                    calls.append(args)
                    Path(args[args.index('-o')+1]).write_bytes(b'fake test binary')
                    if not no_reflection:
                        Path(args[args.index('-reflection-json')+1]).write_text('{}')
                if args[0] == 'val' and fail_validation:
                    return 1
                return 0
            argv = ['compile_ports.py', '--slangc', 'slang', '--expected-version', '2026.8',
                    '--spirv-val', 'val', '--spirv-dis', 'dis', '--dxc', 'dxc',
                    '--target', 'spirv', '--out', str(root/'out')]
            if no_reuse: argv += ['--no-reuse']
            with patch.object(PORTS, '__file__', str(root/'compile_ports.py')), \
                 patch.object(PORTS, 'run', fake_run), patch.object(PORTS.sys, 'argv', argv):
                status = PORTS.main()
            records = json.loads((root/'out/report.json').read_text())
            return status, len(calls), records

    def test_successful_alias(self):
        status, calls, records = self.run_fixture()
        self.assertEqual((status, calls), (0, 1))
        self.assertEqual([r['id'] for r in records], ['a','b'])
        self.assertEqual(records[1]['reused_from'], 'a')
        self.assertEqual(records[0]['artifact_dir'], records[1]['artifact_dir'])
        self.assertEqual(records[0]['command'], records[1]['command'])
        self.assertFalse(any(r['backend_ready'] for r in records))

    def test_no_reuse(self):
        status, calls, records = self.run_fixture(no_reuse=True)
        self.assertEqual((status, calls), (0, 2))
        self.assertTrue(all(r['reused_from'] is None for r in records))

    def test_failure_never_reused(self):
        for kwargs in ({'fail_validation':True}, {'no_reflection':True}):
            status, calls, records = self.run_fixture(**kwargs)
            self.assertEqual((status, calls), (1, 2))
            self.assertTrue(all(r['reused_from'] is None for r in records))


if __name__ == '__main__':
    unittest.main()
