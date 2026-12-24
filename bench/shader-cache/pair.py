"""Start hidden games GAP seconds apart, each on its own copy of a warm cache, and count refused GPU code.
pair.py [--games 2] [--gap 0.3] [--rounds 1] [--map costadelsol] [--exe X] [--set cvar=val ...]"""
import argparse, os, pathlib, shutil, subprocess, sys, tempfile, time
S = pathlib.Path(os.environ.get('DJK_SHADER_BENCH', pathlib.Path(tempfile.gettempdir())/'djk-shader-bench'))
here = pathlib.Path(__file__).parent
p = argparse.ArgumentParser(); p.add_argument('--games', type=int, default=2); p.add_argument('--gap', type=float, default=.3)
p.add_argument('--rounds', type=int, default=1); p.add_argument('--map', default='costadelsol')
p.add_argument('--exe', default=r'C:\Games\JK\DinurdoJK-Faster.exe'); p.add_argument('--set', action='append', default=[])
a = p.parse_args()
def launch(label, cache):
    sets = [x for s in a.set for x in ('--set', s)]
    return subprocess.Popen([sys.executable, here/'run.py', label, cache, '--exe', a.exe, *sets, '--env', 'DINURDOJK_SHADER_PROFILE=1',
        '--', '+map', a.map, '+perfsample', '3', 'a', '+quit'], stdout=subprocess.DEVNULL)
warm = f'warm_{a.map.replace("/", "_")}'
if not (S/'cache'/warm).exists():
    for n in range(2): launch(f'{warm}_{n}', warm).wait()  # The second launch saves what the first did not get to.
for r in range(a.rounds):
    labels = [f'pair{r}{chr(97 + g)}' for g in range(a.games)]
    for label in labels:
        shutil.rmtree(S/'cache'/label, ignore_errors=True); shutil.copytree(S/'cache'/warm, S/'cache'/label)
    games = []
    for label in labels: games.append(launch(label, label)); time.sleep(a.gap)
    for game in games: game.wait()
    subprocess.run([sys.executable, here/'refusals.py', 'log', *labels])
