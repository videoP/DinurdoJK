"""Validate and summarize isolated GPL benchmark runs. Invalid runs are never compared.
Host spans are inclusive worker time, not critical-path wall time. Phase attribution
uses span end time plus monotonic duration; boundary-crossing spans stay separate.
"""
import argparse
from collections import Counter, defaultdict
import json
import ntpath
from pathlib import Path
import re
import statistics

CASES = {'A': (False, False), 'B': (True, False), 'C': (False, True), 'D': (True, True)}
BENCH = re.compile(r'\[GPL BENCH\] event=([\w-]+) unix_us=(\d+)(?: (.*))?$')
SPAN = re.compile(r'\[SHADER PROFILE\] phase=(\S+) thread=\S+ ms=([\d.]+) end_us=(\d+)\s*$')
CONFIG = re.compile(r'\[SHADER PROFILE CONFIG\] GPL=(true|false) native_binary_feature=(true|false)\s*$')
ID = re.compile(r'\[WORLD SHADER ID\] route=(\S+) entry=(\S+) slot=(\w+) compiler=(\w+) physical=(\w+) hit=(true|false)')
PART_REQUEST = re.compile(r'\[VK GPL REQUEST\] request=\d+ part=(input|vertex|fragment|output) key=([0-9a-f]+)\b')
PART_RESULT = re.compile(r'\[VK FAST LINK\] request=\d+ (input|vertex|fragment|output) key=([0-9a-f]+)\b(.*)')
LINK = re.compile(r'\[VK FAST LINK\] request=\d+ assemble_ms=([\d.]+) success=(true|false)\s*$')
NATIVE = re.compile(r'\[(VK (?:BINARY|MONOLITHIC BINARY|GRAPHICS BINARY|VERTEX INPUT BINARY|PRE RASTER BINARY|FRAGMENT OUTPUT BINARY|COMPUTE BINARY))\] request=\d+ .*?\baction=(capture|restore|save|ineligible|rejected-bypass)\b(.*)')


def norm_path(s):
    s = str(s).strip().replace('/', '\\')
    if s.startswith('\\\\?\\UNC\\'):
        s = '\\\\' + s[8:]
    elif s.startswith('\\\\?\\'):
        s = s[4:]
    return ntpath.normcase(ntpath.normpath(s))


def fields(s):
    return dict(re.findall(r'([\w-]+)=([^\s]+)', s or ''))


def read_meta(path):
    try:
        return json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None


def summary_stats(v):
    return {'count': len(v), 'sum_ms': round(sum(v), 3), 'median_ms': round(statistics.median(v), 3), 'max_ms': max(v)}


def gameplay_samples(path, reasons):
    """Check actual gameplay, not just readiness. Never open paths supplied by a log."""
    try:
        text = path.with_suffix('.stdout.txt').read_text(encoding='utf-8', errors='replace')
    except OSError:
        reasons.append('missing gameplay stdout')
        return {}
    samples = {}
    if len(re.findall(r'^WROTE .+\.png$', text, re.M)) != 2:
        reasons.append('expected two gameplay screenshots')
    for mode in ('0', '5'):
        fps = re.findall(rf'^\[JKA PERF SAMPLE\] label=gpl{mode}fps (.+)$', text, re.M)
        diag = re.findall(rf'^inputdiag: captured .*?, (\d+) WM_INPUT message\(s\), (\d+) frame\(s\); .*?surface gen .*? \(0 change\(s\)\).*?GPU FRAME: median ([\d.]+) ms .*? over (\d+) measurement\(s\).*?-gpl{mode}-summary.json$', text, re.M)
        if len(fps) != 1 or len(diag) != 1:
            reasons.append(f'mode {mode} missing stable FPS or GPU capture')
            continue
        data = fields(fps[0])
        mouse, frames, gpu, measurements = diag[0]
        view = 'view=(712 -1449 -66) yaw=90.0 pitch=1.0 '
        if (view not in fps[0] or data.get('shader_mode') != f'{mode}/{mode}'
                or data.get('gpu_frame_avg') != '--' or mouse != '0'
                or int(frames) == 0 or int(measurements) == 0):
            reasons.append(f'mode {mode} unexpected view, input, timing or mode')
            continue
        try:
            if float(data['fps_min']) <= 0 or int(data['windows']) < 2:
                raise ValueError
            samples[mode] = dict(fps=float(data['fps_avg']), frames=int(frames),
                                 gpu_median_ms=float(gpu), gpu_samples=int(measurements))
        except (ValueError, KeyError):
            reasons.append(f'mode {mode} invalid FPS sample')
    return samples


def summarize(path, meta=None):
    path = Path(path)
    meta = read_meta(path) if meta is None else meta
    if not path.is_file():
        return {'file':str(path),'valid':False,'errors':['expected run log is missing']}
    reasons, markers, config = [], [], []
    world_roots, vk_roots, hal_roots = set(), set(), set()
    disabled = False
    failed_lines = []
    span_lines = 0
    readiness = defaultdict(list)
    with path.open(encoding='utf-8', errors='replace') as f:
        for i, raw in enumerate(f, 1):
            line = raw.rstrip()
            span_lines += line.count('[SHADER PROFILE] phase=')
            event = re.search(r'\[WORLD READINESS\] t_ms=([\d.]+) phase=(wait-start mode=5|variant-installed|variant-worker-end)\b', line)
            if event:
                readiness[event[2]].append((float(event[1]), fields(line)))
            m = BENCH.search(line)
            if m:
                markers.append((i, m[1], int(m[2]), fields(m[3])))
            m = CONFIG.search(line)
            if m:
                config.append((m[1] == 'true', m[2] == 'true'))
            for prefix, seen in [('[SHADER PROFILE] isolated world cache=', world_roots), ('[PIPELINE CACHE] isolated Vulkan test directory=', vk_roots), ('[VK DISK CACHE] resolved directory=', hal_roots)]:
                if prefix in line:
                    seen.add(norm_path(line.split(prefix, 1)[1]))
            if '[PIPELINE CACHE] diagnostic Vulkan disk persistence disabled' in line:
                disabled = True
            if re.search(r'\bPANIC at\b|panicked at|\[ERROR wgpu::backend::wgpu_core: Handling wgpu errors as fatal', line):
                failed_lines.append(line[:300])
    expected_events = ['start', 'ready', 'mode-switch', 'ready', 'script-quit']
    if [m[1] for m in markers] != expected_events:
        reasons.append('missing, extra or out-of-order benchmark markers (expected start, ready 0, mode-switch, ready 5, script-quit)')
    if failed_lines:
        reasons.append('fatal error in log')
    if meta is None:
        reasons.append('missing or unreadable launch metadata')
        meta = {}
    if meta.get('state') != 'exited' or meta.get('returncode') != 0:
        reasons.append(f"process did not complete successfully: state={meta.get('state')} returncode={meta.get('returncode')}")
    case = meta.get('case')
    phase = meta.get('phase')
    if case not in CASES or phase not in ('cold','warm') or not isinstance(meta.get('profile'), bool):
        reasons.append('invalid launch metadata')
    else:
        gpl, persist = CASES[case]
        if not config or set(config) != {(gpl, persist)}:
            reasons.append(f'effective GPL/native-binary feature differs from expected {(gpl,persist)}: {config}')
        cache = meta.get('cache')
        if not isinstance(cache,str) or world_roots != {norm_path(cache + '/world_spirv')}:
            reasons.append('world SPIR-V cache isolation not confirmed')
        if persist:
            if not isinstance(cache,str) or vk_roots != {norm_path(cache)} or hal_roots != {norm_path(cache)} or disabled:
                reasons.append('Vulkan disk cache isolation/persistence not confirmed')
        elif not disabled or vk_roots or hal_roots:
            reasons.append('Vulkan disk persistence was not demonstrably disabled')
    if len(markers) == 5 and [m[1] for m in markers] == expected_events:
        start, ready0, switch, ready5, quit = markers
        if not all(a[2] <= b[2] for a,b in zip(markers,markers[1:])) or start[2] <= 0 or ready5[2] <= switch[2]:
            reasons.append('invalid benchmark clock/order')
        if start[3].get('map') != meta.get('map'):
            reasons.append('requested map did not match launch metadata')
        for marker, mode in [(ready0,'0'),(ready5,'5')]:
            info = marker[3]
            if any(info.get(k) != v for k,v in {'mode':mode,'ready':'true','map_ok':'true','requested':mode,'active':mode,'pending':'false'}.items()):
                reasons.append(f'mode {mode} never became ready on requested local map')
        if switch[3] != {'from':'0','to':'5'}:
            reasons.append('did not switch from mode 0 to 5')
    else:
        start = ready0 = switch = ready5 = quit = None
    result = {'file':str(path),'case':case,'phase':phase,'valid':False,'errors':reasons,'config':config,'markers':[{'line':i,'event':event,'unix_us':t,**info} for i,event,t,info in markers]}
    if failed_lines:
        result['fatal_lines'] = failed_lines
    if reasons:
        return result
    result['native_main'] = meta.get('native_main',False)
    if 'gpl0fps' in meta.get('commands', []):
        result['gameplay'] = gameplay_samples(path, reasons)
        if meta.get('gameplay_foreground') is False:
            reasons.append('gameplay lost foreground focus')
        elif 'gameplay_foreground' not in meta:
            result['warning'] = 'Verify focus in both inputdiag event-loop CSVs before comparing legacy captures.'
    native_requests = set()
    result['wall_ms'] = {'startup_to_mode0_ready': round((ready0[2]-start[2])/1000,3), 'mode0_ready_to_switch':round((switch[2]-ready0[2])/1000,3), 'mode_switch_to_mode5_ready':round((ready5[2]-switch[2])/1000,3), 'ready5_to_quit':round((quit[2]-ready5[2])/1000,3)}
    # Non-timing trace events have no common timestamp: classify by log order.
    starts = readiness['wait-start mode=5']
    if len(starts) == 1:
        begin = starts[0][0]
        installed = [(t, f) for t, f in readiness['variant-installed'] if t >= begin]
        if len(installed) == 1:
            end, info = installed[0]
            result['wall_ms']['wait5_start_to_install'] = round(end - begin, 3)
            workers = [f for t, f in readiness['variant-worker-end'] if begin <= t <= end
                       and f.get('job') == info.get('job') and f.get('complete') == 'true']
            if len(workers) == 1 and re.fullmatch(r'[\d.]+', workers[0].get('worker_ms','')):
                result['wall_ms']['variant_worker'] = float(workers[0]['worker_ms'])
    def line_phase(i):
        if i < ready0[0]: return 'startup'
        if i < switch[0]: return 'between'
        if i < ready5[0]: return 'mode_switch'
        return 'tail'
    # Timestamped spans that overlap a boundary cannot be counted as either phase.
    def span_phase(end, duration_ms):
        begin = end - round(duration_ms * 1000)
        for label, lo, hi in [('startup',start[2],ready0[2]),('between',ready0[2],switch[2]),('mode_switch',switch[2],ready5[2]),('tail',ready5[2],float('inf'))]:
            if begin >= lo and end <= hi: return label
        return 'cross_boundary_or_outside'
    buckets = defaultdict(lambda: {'spans':defaultdict(list),'ids':defaultdict(lambda:{'requests':0,'hits':0,'slots':set(),'compiler':set(),'physical':set()}),'gpl':Counter(),'parts':set(),'native':Counter()})
    with path.open(encoding='utf-8',errors='replace') as f:
        for i, line in enumerate(f,1):
            m=SPAN.search(line)
            if m:
                ms=float(m[2]); buckets[span_phase(int(m[3]),ms)]['spans'][m[1]].append(ms)
            row=buckets[line_phase(i)]
            m=ID.search(line)
            if m:
                record=row['ids'][m[1]+'/'+m[2]]; record['requests']+=1; record['hits']+=m[6]=='true'
                for k,v in zip(('slots','compiler','physical'),m.group(3,4,5)): record[k].add(v)
            m=PART_REQUEST.search(line)
            if m:
                row['parts'].add((m[1],m[2])); row['gpl'][m[1]+'.requests']+=1
            m=PART_RESULT.search(line)
            if m:
                info=fields(m[3])
                for flag,event in [('memory_hit','memory_hit'),('final_code_hit','final_code_hit'),('failed','failed')]:
                    if info.get(flag)=='true': row['gpl'][m[1]+'.'+event]+=1
                if 'driver_ms' in info and 'success' in info:
                    row['gpl'][m[1]+'.driver_create.'+info['success']]+=1
            m=LINK.search(line)
            if m: row['gpl']['link.'+('success' if m[2]=='true' else 'failed')]+=1
            if re.search(r'\[VK GPL RESIDENT\] evicted=true\b',line): row['gpl']['resident.evicted']+=1
            if re.search(r'\[VK GPL RESIDENT\] transient_slot all_slots_busy=true\b',line): row['gpl']['resident.transient']+=1
            event=re.search(r'\[VK FAST LINK\] request=(\d+) (thread|bypass|assemble_ms|fallback)=(\S+)',line)
            if event:
                request,kind,value=event.groups()
                if kind=='bypass':
                    row['gpl']['bypass']+=1
                    row['gpl']['bypass.'+value]+=1
                if kind=='thread' and ' vs=vs_main fs=fs_main modules=game-native/game-native ' in line:
                    native_requests.add(request)
                    row['gpl']['native_main.requests']+=1
                elif request in native_requests:
                    if m:
                        row['gpl']['native_main.link.'+m[2]]+=1
                    elif kind=='bypass':
                        row['gpl']['native_main.bypass.'+value]+=1
            if re.search(r'\[VK FAST LINK\] request=\d+ fallback=',line): row['gpl']['fallback']+=1
            m=NATIVE.search(line)
            if m:
                info=fields(m[3]); key=m[1]+'/'+m[2]
                if m[2] in ('restore','capture'): key+='.'+info.get('success','unknown')
                elif m[2]=='save':
                    # pipeline_binaries::save returns Option<(part_count, byte_count)>.
                    # Parse the full tuple because fields() splits at the embedded space.
                    saved = re.search(r'\bresult=Some\(\((\d+),\s*(\d+)\)\)', m[3])
                    if saved:
                        row['native'][key+'.parts'] += int(saved[1])
                        row['native'][key+'.logical_bytes'] += int(saved[2])
                        key += '.ok'
                    else:
                        key += '.not_ok' if info.get('result') == 'None' else '.unknown'
                row['native'][key]+=1
    if meta.get('profile'):
        total_spans=sum(sum(len(v) for v in b['spans'].values()) for b in buckets.values())
        result['unparsed_span_records'] = span_lines - total_spans
        links=sum(b['gpl']['link.success'] for b in buckets.values())
        result['switch_links'] = buckets['mode_switch']['gpl']['link.success']
        if result['native_main'] and not any(b['gpl']['native_main.link.true'] for b in buckets.values()):
            reasons.append('native main trial requested but no successful native main link observed')
        if CASES[case][0] and links and not result['switch_links']:
            result['warning'] = 'GPL links occurred outside the mode switch only. Check eligibility before attributing switch time to GPL.'
        if not total_spans: reasons.append('detailed profiling requested but no timed spans found')
        if CASES[case][0] and not links: reasons.append('GPL enabled but no successful GPL links observed; cannot compare GPL')
        if not CASES[case][0] and links: reasons.append('GPL links observed with GPL disabled')
    if reasons:
        result.pop('wall_ms',None)
        return result
    result['valid']=True
    result['buckets']={label:{'phase_timings':{k:summary_stats(v) for k,v in sorted(b['spans'].items())},'world_ids':{k:{field:len(value) if isinstance(value,set) else value for field,value in record.items()} for k,record in sorted(b['ids'].items())},'gpl_events':dict(b['gpl']),'gpl_unique_traced_part_keys':len(b['parts']),'native_actions':dict(b['native'])} for label,b in sorted(buckets.items())}
    return result


def collect(root):
    if not root.is_dir():
        return [summarize(root)]
    paths=set(root.glob('*/cold.log')) | set(root.glob('*/warm.log'))
    paths.update(p.with_suffix('.log') for p in root.glob('*/cold.json'))
    paths.update(p.with_suffix('.log') for p in root.glob('*/warm.json'))
    plan=root/'plan.json'
    if plan.exists():
        try:
            for case, phase in json.loads(plan.read_text(encoding='utf-8'))['runs']:
                if case not in CASES or phase not in ('cold','warm'): raise ValueError('invalid run')
                paths.add(root/case/(phase+'.log'))
        except (OSError,ValueError,KeyError,TypeError):
            return [{'file':str(plan),'valid':False,'errors':['invalid benchmark plan']}]
    return [summarize(p) for p in sorted(paths)]


def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('root',type=Path); args=p.parse_args()
    rows=collect(args.root)
    print(json.dumps(rows,indent=2))
    return 0 if rows and all(r['valid'] for r in rows) else 1

if __name__=='__main__':
    raise SystemExit(main())
