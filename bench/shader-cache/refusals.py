"""Saved GPU code the NVIDIA driver refused.
refusals.py log LABEL...      per run.py launch: tried, refused, and when (seconds after launch)
refusals.py marks DIR [DAY]   bursts of rejected-v1-* marks in a cache folder (read only), DAY = YYYY-MM-DD"""
import collections, datetime, os, pathlib, re, sys, tempfile
S = pathlib.Path(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
if sys.argv[1] == 'log':
    for label in sys.argv[2:]:
        tried = collections.Counter(); refused = collections.Counter(); rebuilt = 0
        for line in open(S/'out'/f'{label}.log', encoding='utf-8', errors='replace'):
            m = re.match(r' *([\d.]+) ', line)
            if not m: continue
            second = int(float(m[1]))
            tried[second] += line.count('phase=vk.restore_handles')
            refused[second] += line.count('restore pipeline failed')
            rebuilt += line.count('phase=vk.ordinary_driver_create')
        print(f'{label}: tried {sum(tried.values())}, refused {sum(refused.values())}, built the ordinary way {rebuilt}',
              {s: n for s, n in sorted(refused.items()) if n} or '')
else:
    day = sys.argv[3] if len(sys.argv) > 3 else None
    times = sorted(f.stat().st_mtime for f in pathlib.Path(sys.argv[2]).rglob('rejected-v1-*'))
    bursts = []
    for t in times:
        if bursts and t - bursts[-1][1] <= 20: bursts[-1][1:] = [t, bursts[-1][2] + 1]
        else: bursts.append([t, t, 1])
    at = lambda t: datetime.datetime.fromtimestamp(t).strftime('%Y-%m-%d %H:%M:%S')
    print(len(times), 'marks')
    for a, b, n in bursts:
        if day is None or at(a).startswith(day): print(f'{at(a)} -> {at(b)[11:]}  {n}')
