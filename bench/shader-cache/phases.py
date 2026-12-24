"""phases.py LABEL...: load time, recompiles and time per compile phase.
Run with --env DINURDOJK_SHADER_PROFILE=1. Sums are thread time and nested."""
import collections, os, pathlib, re, sys, tempfile
os.chdir(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
for name in sys.argv[1:]:
    phases = collections.defaultdict(list); misses = 0; entered = '-'
    for line in open(f'out/{name}.log', encoding='utf-8', errors='replace'):
        m = re.search(r'phase=(\S+) thread=\S+ ms=([\d.]+)', line)
        if m: phases[m[1]].append(float(m[2]))
        misses += 'SLANG CACHE MISS' in line
        if 'Entered local game' in line: entered = line.split()[0]
    print(f'== {name}: in game at {entered} s, {misses} world recompiles')
    for k, v in sorted(phases.items(), key=lambda x: -sum(x[1]))[:16]:
        print(f'  {k:32} n={len(v):5} sum={sum(v)/1000:7.1f}s max={max(v)/1000:6.2f}s')
