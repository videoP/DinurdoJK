#!/usr/bin/env python3
"""Compare controlled impulse captures (s_captureMix N float).

Requires Python 3 only. Captures must use the same gain, duration, rate, source,
listener and acoustic settings. Repeat runs are not sample-coherent stems.
"""
import argparse
import array
import json
import math
import struct
import sys
from pathlib import Path


def load(path):
    raw = Path(path).read_bytes()
    if raw[:4] != b'RIFF' or raw[8:12] != b'WAVE':
        raise ValueError(f'{path}: not RIFF WAVE')
    fmt = data = None
    pos = 12
    while pos + 8 <= len(raw):
        tag, size = struct.unpack_from('<4sI', raw, pos)
        start = pos + 8
        if start + size > len(raw):
            raise ValueError(f'{path}: truncated chunk')
        if tag == b'fmt ':
            fmt = struct.unpack_from('<HHIIHH', raw, start)
        elif tag == b'data':
            data = raw[start:start + size]
        pos = start + size + (size & 1)
    if not fmt or data is None or fmt[1] != 2 or fmt[0] != 3 or fmt[5] != 32:
        raise ValueError(f'{path}: expected stereo IEEE float32 WAV (s_captureMix N float)')
    samples = array.array('f')
    samples.frombytes(data)
    if sys.byteorder != 'little':
        samples.byteswap()
    if len(samples) % 2 or not all(math.isfinite(x) for x in samples):
        raise ValueError(f'{path}: invalid stereo or non-finite samples')
    return fmt[2], samples[::2], samples[1::2]


def db_ratio(a, b):
    if a <= 0 or b <= 0:
        return None
    return 10 * math.log10(a / b)


def slope_fit(points):
    n = len(points)
    if n < 5:
        return None
    mx = sum(x for x, _ in points) / n
    my = sum(y for _, y in points) / n
    xx = sum((x - mx)**2 for x, _ in points)
    yy = sum((y - my)**2 for _, y in points)
    xy = sum((x - mx)*(y - my) for x, y in points)
    if xx <= 0 or yy <= 0 or xy >= 0:
        return None
    return {'seconds': -60 * xx / xy, 'r2': xy*xy/(xx*yy)}


def measure(rate, left, right):
    left = array.array("f", left); right = array.array("f", right)
    # 10 ms energy bins; sum channel energy, never sum pressure (phase cancellation).
    step = max(1, round(rate * 0.01))
    count = len(left) // step
    if count < 30:
        raise ValueError('capture too short')
    bins = [sum(l*l+r*r for l, r in zip(left[i:i+step], right[i:i+step]))
            for i in range(0, count*step, step)]
    noise = sum(bins[-max(10, count//10):]) / max(10, count//10)
    peak = max(bins)
    # Reject a silent or noise-dominated measurement rather than invent a decay.
    onset = next((i for i,v in enumerate(bins) if v > max(peak*1e-4, noise*10, 1e-30)), None)
    peak_sample = max(max(map(abs, left), default=0), max(map(abs, right), default=0))
    result = {'peak_amplitude': peak_sample, 'duration_s': len(left)/rate,
              'noise_floor_bin_energy': noise, 'onset_s': None, 'energy': 0.0,
              'C80_db': None, 'T20': None, 'T30': None, 'stereo_correlation': None}
    if onset is None:
        return result
    result['onset_s'] = onset*step/rate
    # End at the last bin clearly above the measured floor. Use tail noise
    # subtraction, but do not integrate the noise-dominated end of the record.
    end = max(i for i,v in enumerate(bins) if v > max(noise*10, peak*1e-9, 1e-30)) + 1
    energy = [max(v-noise, 0) for v in bins[onset:end]]
    total = sum(energy)
    result['energy'] = total
    early = min(len(energy), round(.08*rate/step))
    result['C80_db'] = db_ratio(sum(energy[:early]), sum(energy[early:]))
    start_samp = onset*step
    end_samp = end*step
    a = left[start_samp:end_samp]; b = right[start_samp:end_samp]
    ma = sum(a)/len(a); mb = sum(b)/len(b)
    aa = sum((v-ma)**2 for v in a); bb = sum((v-mb)**2 for v in b)
    if aa and bb:
        result['stereo_correlation'] = sum((l-ma)*(r-mb) for l,r in zip(a,b))/math.sqrt(aa*bb)
    remaining = total
    edc = []
    for i, value in enumerate(energy):
        if remaining <= 0: break
        edc.append((i*step/rate, db_ratio(remaining,total)))
        remaining -= value
    dynamic = db_ratio(peak, noise) if noise else None
    result['peak_to_noise_db'] = dynamic
    for key, bottom in [('T20',-25), ('T30',-35)]:
        if (dynamic is None or dynamic >= -bottom+10) and edc and edc[-1][1] <= bottom:
            points = [(t,y) for t,y in edc if y is not None and bottom <= y <= -5]
            fit = slope_fit(points)
            if fit and points[0][1] >= -8 and points[-1][1] <= bottom+3 and fit['r2'] >= .85:
                result[key] = fit
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('direct'); p.add_argument('wet'); p.add_argument('final')
    p.add_argument('--output', help='also write JSON to this path')
    args = p.parse_args()
    results = {}; rates = set(); lengths = set()
    for name in ('direct','wet','final'):
        rate, left, right = load(getattr(args,name))
        rates.add(rate); lengths.add(len(left))
        results[name] = measure(rate,left,right)
        # Optional octave-band decay with a causal filter on each channel.
        try:
            import numpy as np
            from scipy.signal import butter, sosfilt
        except ImportError:
            continue
        results[name]['octave_bands'] = {}
        for center in (125,250,500,1000,2000,4000,8000):
            lo, hi = center / math.sqrt(2), center * math.sqrt(2)
            if hi >= rate/2: continue
            sos = butter(4,[lo,hi],btype='bandpass',fs=rate,output='sos')
            filtered = measure(rate, sosfilt(sos,np.asarray(left)), sosfilt(sos,np.asarray(right)))
            results[name]['octave_bands'][str(center)] = {k:filtered[k] for k in ('energy','T20','T30')}
    if len(rates) != 1 or len(lengths) != 1:
        raise ValueError('sample rates and durations must match')
    results['wet_direct_energy_db'] = db_ratio(results['wet']['energy'],results['direct']['energy'])
    results['warning'] = ('Controlled repeat captures, not sample-aligned stems. C80 on final is a 10 ms-bin approximation. '
                          'T20/T30 extrapolate to 60 dB; null means insufficient range or fit. '
                          'Broadband and optional octave-band results include playback/HRTF and must be treated as comparative diagnostics.')
    report = json.dumps(results,indent=2,allow_nan=False)
    print(report)
    if args.output: Path(args.output).write_text(report+'\n',encoding='utf-8')


if __name__ == '__main__':
    try: main()
    except (ValueError,OSError,struct.error) as exc: sys.exit(str(exc))
