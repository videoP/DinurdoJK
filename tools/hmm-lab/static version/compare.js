'use strict';
(() => {

// Shared by the browser and the small Node comparison command. One tile, no
// pre-filtering. All methods receive the exact same prepared bytes.
const algorithms = ['Periodic Delaunay', 'Projected simplification', 'Straight bevels',
  'Feature contours', 'Regularized shapes', 'Primitive prior'];
const classic = ['Periodic HMM', 'Projected simplification', 'Straight strips / bevels',
  'Feature-aligned contours', 'Regularized shapes', 'Primitive prior', 'Robust fitted TIN',
  'Orthogonal fitted panels', 'Conforming RMS quadtree', 'Coherent fitted contours',
  'RMS-driven fitted TIN', 'Noise-adaptive fitted TIN', 'Fitted breaklines'];
const meshName = id => typeof id === 'number' ? algorithms[id] : 'JS · '+classic[Number(id.slice(2))];
const methods = {
  rend2: 'Rend2', vision: 'VisionJK', directx: 'DirectXTex', three: 'Three.js r71',
  nh: 'Authored · NH', n: 'Authored · N', red: 'Height · red', diffuse: 'Diffuse',
};
const packed = ['rend2', 'vision', 'nh'];
const stops = ['Tolerance reached', 'Triangle limit', 'Exact', 'Invalid input', 'Constrained bevels',
  'Fitted strips', 'Feature contours', 'Regularized shapes', 'Primitive prior', 'Filtered Delaunay'];

// Browser comparisons use a disposable worker. The Node command stays native.
function classicRequest(message, signal) {
  signal.throwIfAborted();
  const worker = new Worker(globalThis.HmmBrowser.workerUrl());
  let abort, timer;
  return new Promise((resolve, reject) => {
    abort = () => reject(signal.reason);
    signal.addEventListener('abort', abort, { once: true });
    timer = setTimeout(() => reject(Error('JS mesher timed out')), 120000);
    worker.onerror = e => reject(Error(e.message || 'JS worker failed'));
    worker.onmessage = ({ data }) => data.error ? reject(Error(data.error)) : resolve(data);
    worker.postMessage(message);
  }).finally(() => {
    clearTimeout(timer);
    signal.removeEventListener('abort', abort);
    worker.terminate();
  });
}

function client(base = '', runClassic = classicRequest) {
  async function request(path, body, signal) {
    const response = await fetch(base + path, { method: body ? 'POST' : 'GET', body, signal });
    if (!response.ok) {
      const text = await response.text();
      throw Error(text.match(/Error code explanation: \d+ - (.*?)\.<\/p>/s)?.[1] ||
        text.match(/Message: (.*?)<\/p>/)?.[1] || response.statusText);
    }
    return response;
  }
  return {
    async corpus() { return (await request('/corpus')).json(); },
    async classicField(material, size, signal) {
      const file = material.diffuse;
      const blob = typeof file === 'string' ? await (await request(file, null, signal)).blob() : file;
      const { buffer } = await classicRequest({ source: { name: file.name || file, blob }, size }, signal);
      const [width, height] = new Uint32Array(buffer, 0, 2);
      return { buffer, width, height, samples: new Uint8Array(buffer, 8) };
    },
    async map(material, method, signal) {
      const file = material[method] || material.diffuse;
      if (!file || (!material[method] && !['rend2','vision','directx','three'].includes(method))) {
        throw Error('Missing ' + method + ' input');
      }
      const blob = typeof file === 'string' ? await (await request(file, null, signal)).blob() : file;
      const format = /\.tga$/i.test(file.name || file) ? 'tga' : 'auto';
      const args = new URLSearchParams({ format, shader: material.shader, method: material[method] ? 'input' : method });
      const buffer = await (await request('/map?' + args, blob, signal)).arrayBuffer();
      const [width, height, strength] = new Uint32Array(buffer, 0, 3);
      return { buffer, width, height, strength, pixels: new Uint8Array(buffer, 12) };
    },
    async field(map, channel, size, signal) {
      const args = new URLSearchParams({ channel, size });
      const buffer = await (await request('/field?' + args, map.buffer, signal)).arrayBuffer();
      const [width, height] = new Uint32Array(buffer, 0, 2);
      return { buffer, width, height, samples: new Uint8Array(buffer, 8) };
    },
    async mesh(field, algorithm, tolerance, budget, signal) {
      const args = new URLSearchParams({ algorithm, tolerance, budget, format: 'field' });
      const js = typeof algorithm === 'string'
        ? await runClassic({ field, mode: Number(algorithm.slice(2)), tolerance, budget }, signal)
        : null;
      const data = js ? js.buffer : await (await request('/mesh?' + args, field.buffer, signal)).arrayBuffer();
      const [magic, w, h, source, projected, nv, ni, stop, us] = new Uint32Array(data, 0, 9);
      const offset = (40 + w*h + 3) & ~3;
      if (magic !== 0x314d4d48 || w !== field.width || h !== field.height ||
          offset + nv*20 + ni*4 !== data.byteLength || ni % 3) throw Error('Invalid mesh response');
      const vertices = new Float32Array(data, offset, nv*5);
      const indices = new Uint32Array(data, offset + nv*20, ni);
      const { surface, errors } = measure(field, vertices, indices);
      let route = js ? js.route : stops[stop];
      if (algorithm >= 2 && stop < 4) route = 'Delaunay fallback · ' + route;
      if (algorithm === 1) route += projected === ni/3 ? ' · no reduction' : ' · simplified';
      const summary = { algorithm, name: meshName(algorithm), route, tolerance, budget,
        source, projected, triangles: ni/3, vertices: nv, buildMs: us/1000, ...errors };
      return { vertices, indices, surface, summary };
    },
  };
}

// Sample the final clipped and simplified triangles at texel centers. Source
// residuals aren't comparable when a structural method fits a filtered signal.
function measure({ width: w, height: h, samples }, vertices, indices) {
  const surface = new Float32Array(w*h).fill(NaN);
  // Inverse of project_tile's one-tile scale, independent of display gain.
  const relief = 0.03 * (w+h);
  const point = i => [vertices[i*5+3]*w - 0.5, vertices[i*5+4]*h - 0.5,
    vertices[i*5+1]*Math.max(w,h)/relief + 0.5];
  let conflicts = 0, degenerates = 0;
  for (let i=0; i<indices.length; i+=3) {
    const [x,y,z] = point(indices[i]);
    const [bx,by,bz] = point(indices[i+1]);
    const [cx,cy,cz] = point(indices[i+2]);
    const dx=bx-x, dy=by-y, ex=cx-x, ey=cy-y, det=dx*ey-dy*ex;
    if (!Number.isFinite(det) || Math.abs(det)<1e-10) { degenerates++; continue; }
    const left=Math.max(0, Math.ceil(Math.min(x,bx,cx)-1e-5));
    const top=Math.max(0, Math.ceil(Math.min(y,by,cy)-1e-5));
    const right=Math.min(w-1, Math.max(x,bx,cx)+1e-5);
    const bottom=Math.min(h-1, Math.max(y,by,cy)+1e-5);
    for (let row=top; row<=bottom; row++) {
      for (let col=left; col<=right; col++) {
        const u=((col-x)*ey-(row-y)*ex)/det, v=((row-y)*dx-(col-x)*dy)/det;
        if (Math.min(u,v,1-u-v)<-1e-5) continue;
        const k=row*w+col, value=z+u*(bz-z)+v*(cz-z);
        if (Math.abs(surface[k]-value)>1e-4) conflicts++;
        surface[k]=value;
      }
    }
  }
  let sum=0, peak=0, missing=0, angle=0;
  for (let k=0; k<surface.length; k++) {
    if (!Number.isFinite(surface[k])) { missing++; continue; }
    const error=Math.abs(surface[k]-samples[k]/255);
    peak=Math.max(peak,error);
    sum+=error*error;
    // Compare local inclinations in world units, including both wrap edges.
    const r=(k+1)%w ? k+1 : k+1-w, b=(k+w)%surface.length;
    const ax=(samples[r]-samples[k])*relief/255, ay=(samples[b]-samples[k])*relief/255;
    const bx=(surface[r]-surface[k])*relief, by=(surface[b]-surface[k])*relief;
    const dot=(1+ax*bx+ay*by)/Math.sqrt((1+ax*ax+ay*ay)*(1+bx*bx+by*by));
    angle+=Math.acos(Math.max(-1, Math.min(1,dot)));
  }
  const valid = !missing && !conflicts && !degenerates;
  const errors = { missing, conflicts, degenerates,
    rms: valid ? Math.sqrt(sum/surface.length) : null, peak: valid ? peak : null,
    meanSlopeDegrees: valid ? angle*180/Math.PI/surface.length : null };
  if (valid) Object.assign(errors, globalThis.hmmShapeMetrics(
    Float32Array.from(samples, value => value/255), surface, w, h));
  return { surface, errors };
}

globalThis.HmmCompare={ algorithms, classic, client, meshName, methods, packed, measure, classicRequest };
})();
