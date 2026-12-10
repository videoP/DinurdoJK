// HMM Lab browser experiments. This file runs in a Web Worker.
'use strict';

const wrap = (index, length) => (index % length + length) % length;

function decodeTga(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const width = view.getUint16(12, true), height = view.getUint16(14, true);
  const type = bytes[2], stride = bytes[16] / 8, origin = bytes[17];
  if (bytes[1] || ![2, 3, 10, 11].includes(type) ||
      !((type === 3 || type === 11) ? stride === 1 : [3, 4].includes(stride))) {
    throw new Error('Choose an 8-bit grayscale, 24-bit RGB, or 32-bit RGBA TGA.');
  }
  checkSize(width, height);
  const rgba = new Uint8ClampedArray(width * height * 4);
  const rle = type === 10 || type === 11;
  let offset = 18 + bytes[0], pixel = 0;
  while (pixel < width * height) {
    const packet = rle ? bytes[offset++] : 0;
    const count = (packet & 127) + 1;
    const flat = (packet & 128) !== 0;
    const payload = stride * (flat ? 1 : count);
    if (offset + payload > bytes.length || pixel + count > width * height) {
      throw new Error('Incomplete TGA image.');
    }
    for (let i = 0; i < count; i++, pixel++) {
      const X = pixel % width, Y = Math.floor(pixel / width);
      const x = origin & 16 ? width - 1 - X : X;
      const y = origin & 32 ? Y : height - 1 - Y;
      const input = offset + (flat ? 0 : i * stride), out = (y * width + x) * 4;
      rgba[out] = bytes[input + (stride === 1 ? 0 : 2)];
      rgba[out + 1] = bytes[input + (stride === 1 ? 0 : 1)];
      rgba[out + 2] = bytes[input];
      rgba[out + 3] = stride === 4 ? bytes[input + 3] : 255;
    }
    offset += payload;
  }
  return { rgba, width, height };
}

function checkSize(width, height) {
  if (Math.min(width, height) < 2 || Math.max(width, height) > 8192) {
    throw new Error('Choose an image between 2 and 8192 pixels on each axis.');
  }
}

async function decode(source) {
  if (source.name.toLowerCase().endsWith('.tga')) {
    return decodeTga(new Uint8Array(await source.blob.arrayBuffer()));
  }
  let image;
  try {
    image = await createImageBitmap(source.blob, { colorSpaceConversion: 'none' });
  } catch {
    throw new Error('Could not decode this texture. Try PNG, JPEG, WebP, or TGA.');
  }
  try {
    const { width, height } = image;
    checkSize(width, height);
    const context = new OffscreenCanvas(width, height).getContext('2d', { willReadFrequently: true });
    context.drawImage(image, 0, 0);
    return { rgba: context.getImageData(0, 0, width, height).data, width, height };
  } finally {
    image.close();
  }
}

function prepare({ rgba, width: w, height: h }, maxSize, channel) {
  const scale = Math.min(1, maxSize / Math.max(w, h));
  const width = Math.round(w * scale), height = Math.round(h * scale);
  checkSize(width, height);
  const source = new Uint8Array(w * h);
  let highest = 1;
  for (let i = 0; i < source.length; i++) {
    const p = i * 4;
    if (channel === 'rend2') {
      const y = (rgba[p] >> 2) + (rgba[p + 1] >> 1) + (rgba[p + 2] >> 2);
      source[i] = (y * y / 255) | 0;
      highest = Math.max(highest, source[i]);
    } else {
      source[i] = rgba[p + (channel === 'alpha' ? 3 : 0)];
    }
  }
  if (channel === 'rend2') for (let i = 0; i < source.length; i++) source[i] += 255 - highest;
  if (scale === 1) return { samples: source, width, height };

  const samples = new Uint8Array(width * height);
  for (let y = 0; y < height; y++) {
    const y0 = Math.floor(y * h / height), y1 = Math.floor((y + 1) * h / height);
    for (let x = 0; x < width; x++) {
      const x0 = Math.floor(x * w / width), x1 = Math.floor((x + 1) * w / width);
      let sum = 0;
      for (let j = y0; j < y1; j++) {
        for (let i = x0; i < x1; i++) sum += source[j * w + i];
      }
      samples[y * width + x] = sum / ((x1 - x0) * (y1 - y0));
    }
  }
  return { samples, width, height };
}

function bilateral({ samples, width, height }, radius, sigma) {
  const range = Float32Array.from({ length: 256 }, (_, i) => Math.exp(-0.5 * (i / sigma) ** 2));
  const offsets = [];
  for (let y = -radius; y <= radius; y++) {
    for (let x = -radius; x <= radius; x++) {
      offsets.push([x, y, Math.exp(-(x * x + y * y) / (2 * (radius * 0.6) ** 2))]);
    }
  }
  const result = new Uint8Array(samples.length);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const center = samples[y * width + x];
      let sum = 0, total = 0;
      for (const [dx, dy, weight] of offsets) {
        const neighbor = samples[wrap(y + dy, height) * width + wrap(x + dx, width)];
        const w = weight * range[Math.abs(neighbor - center)];
        sum += neighbor * w;
        total += w;
      }
      result[y * width + x] = Math.round(sum / total);
    }
  }
  return result;
}

function makeField({ samples, width, height }) {
  const stride = width + 1;
  const values = new Uint8Array(stride * (height + 1));
  for (let y = 0; y <= height; y++) {
    values.set(samples.subarray((y % height) * width, (y % height + 1) * width), y * stride);
    values[y * stride + width] = values[y * stride];
  }
  return { width, height, stride, values,
    point: (x, y) => y * stride + x,
    at: (x, y) => values[y * stride + x],
    x: p => p % stride, y: p => Math.floor(p / stride) };
}

function triangleError(field, a, b, c, vertices) {
  const [ax, ay, za] = vertices ? vertices[a] : [field.x(a), field.y(a), field.values[a]];
  const [bx, by, zb] = vertices ? vertices[b] : [field.x(b), field.y(b), field.values[b]];
  const [cx, cy, zc] = vertices ? vertices[c] : [field.x(c), field.y(c), field.values[c]];
  const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
  let error = 0, candidate;
  const left = Math.min(ax, bx, cx), right = Math.max(ax, bx, cx);
  const edges = [[ax, ay, bx, by], [bx, by, cx, cy], [cx, cy, ax, ay]];
  for (let y = Math.min(ay, by, cy); y <= Math.max(ay, by, cy); y++) {
    let start = left, end = right;
    // Restrict the scan to this row's intersection with the triangle.
    for (const [x0, y0, x1, y1] of edges) {
      if (y0 === y1) continue;
      const x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
      if ((y1 > y0) === (area > 0)) end = Math.min(end, Math.floor(x + 1e-8));
      else start = Math.max(start, Math.ceil(x - 1e-8));
    }
    for (let x = start; x <= end; x++) {
      const wa = ((bx - x) * (cy - y) - (by - y) * (cx - x)) / area;
      const wb = ((cx - x) * (ay - y) - (cy - y) * (ax - x)) / area;
      const estimated = wa * (za - zc) + wb * (zb - zc) + zc;
      const p = field.point(x, y);
      const residual = Math.abs(estimated - field.values[p]);
      if (residual > error + 1e-8) {
        error = residual;
        candidate = p;
      }
    }
  }
  return { error, candidate };
}

class MaxHeap {
  values = [];
  push(item) {
    const values = this.values;
    let i = values.length;
    values.push(item);
    while (i > 0) {
      const parent = (i - 1) >> 1;
      if (values[parent].error >= item.error) break;
      values[i] = values[parent];
      i = parent;
    }
    values[i] = item;
  }
  pop() {
    const values = this.values;
    const first = values[0], last = values.pop();
    if (!values.length) return first;
    let i = 0;
    while (2 * i + 1 < values.length) {
      let child = 2 * i + 1;
      if (values[child + 1]?.error > values[child].error) child++;
      if (values[child].error <= last.error) break;
      values[i] = values[child];
      i = child;
    }
    values[i] = last;
    return first;
  }
}

// Greedy height-error refinement, with a local Delaunay flip after each split.
function adaptiveTriangles(field, tolerance, budget) {
  const { width, height, point, values, x, y } = field;
  const edgeKey = (a, b) => Math.min(a, b) * values.length + Math.max(a, b);
  const orient = (a, b, c) => (x(b) - x(a)) * (y(c) - y(a)) - (y(b) - y(a)) * (x(c) - x(a));
  const faces = new Set(), adjacency = new Map(), heap = new MaxHeap();
  const edges = ([a, b, c]) => [[a, b], [b, c], [c, a]];
  function add(a, b, c) {
    const area = orient(a, b, c);
    if (!area) return null;
    const face = { corners: area > 0 ? [a, b, c] : [a, c, b] };
    faces.add(face);
    for (const [a, b] of edges(face.corners)) {
      const key = edgeKey(a, b);
      const adjacent = adjacency.get(key);
      if (adjacent) adjacent.push(face);
      else adjacency.set(key, [face]);
    }
    return face;
  }
  function remove(face) {
    faces.delete(face);
    for (const [a, b] of edges(face.corners)) {
      const key = edgeKey(a, b), adjacent = adjacency.get(key);
      if (adjacent.length === 1) adjacency.delete(key);
      else adjacent.splice(adjacent.indexOf(face), 1);
    }
  }
  function evaluate(face) {
    Object.assign(face, triangleError(field, ...face.corners));
    heap.push(face);
  }
  function insideCircle(face, p) {
    const [a, b, c] = face.corners.map(q => [x(q) - x(p), y(q) - y(p)]);
    const wedge = (l, r) => l[0] * r[1] - l[1] * r[0];
    const norm = q => q[0] * q[0] + q[1] * q[1];
    return norm(a) * wedge(b, c) + norm(b) * wedge(c, a) + norm(c) * wedge(a, b) > 0;
  }
  function insert(p, removed) {
    const border = removed.flatMap(face => edges(face.corners));
    for (const face of removed) remove(face);
    const pending = [], added = [];
    function addAcross(a, b) {
      const face = add(a, b, p);
      if (face) {
        pending.push([a, b, face]);
        added.push(face);
      }
    }
    for (const [a, b] of border) addAcross(a, b);
    while (pending.length) {
      const [a, b, face] = pending.pop();
      if (!faces.has(face)) continue;
      const neighbor = adjacency.get(edgeKey(a, b)).find(other => other !== face);
      if (!neighbor) continue;
      const q = neighbor.corners.find(q => q !== a && q !== b);
      if (!insideCircle(face, q) || orient(p, q, a) * orient(p, q, b) >= 0) continue;
      remove(face);
      remove(neighbor);
      addAcross(a, q);
      addAcross(q, b);
    }
    for (const face of added) if (faces.has(face)) evaluate(face);
  }

  const [a, b, c, d] = [point(0, 0), point(width, 0), point(width, height), point(0, height)];
  evaluate(add(a, b, c));
  evaluate(add(a, c, d));
  let stop = 'height error reached';
  while (heap.values.length) {
    const face = heap.pop();
    if (!faces.has(face)) continue;
    const p = face.candidate;
    if (p === undefined || face.error <= tolerance) break;
    if (faces.size + 2 > budget) {
      stop = 'triangle budget reached';
      break;
    }
    const edge = edges(face.corners).find(([a, b]) => orient(a, b, p) === 0);
    const touching = edge ? [...adjacency.get(edgeKey(...edge))] : [face];
    insert(p, touching);
    if (touching.length === 1 && edge) {
      // Mirror boundary subdivisions so repeated tiles meet without gaps.
      const axis = x(p) === 0 || x(p) === width ? 'x' : 'y';
      const mirrored = axis === 'x' ? point(width - x(p), y(p)) : point(x(p), height - y(p));
      const along = axis === 'x' ? y : x, cross = axis === 'x' ? x : y;
      for (const candidate of faces) {
        const shared = edges(candidate.corners).some(([a, b]) => {
          return cross(a) === cross(mirrored) && cross(b) === cross(mirrored) &&
            (along(a) - along(mirrored)) * (along(b) - along(mirrored)) < 0;
        });
        if (shared) {
          insert(mirrored, [candidate]);
          break;
        }
      }
    }
  }

  const points = [], indices = [], remap = new Map();
  let residual = 0;
  for (const face of faces) {
    residual = Math.max(residual, face.error);
    for (const p of face.corners) {
      if (!remap.has(p)) {
        remap.set(p, points.length);
        points.push([x(p), y(p), values[p]]);
      }
      indices.push(remap.get(p));
    }
  }
  return { points, indices, residual, description: `Adaptive triangles · ${stop}` };
}

function gridDiagonal(points, a, b, c, d) {
  return Math.abs(points[a][2] - points[c][2]) <= Math.abs(points[b][2] - points[d][2]);
}

function meshGrid(field, xs, ys, sample, description) {
  const points = [], indices = [];
  for (const y of ys) for (const x of xs) points.push([x, y, sample(x, y)]);
  for (let y = 0; y < ys.length - 1; y++) {
    for (let x = 0; x < xs.length - 1; x++) {
      const a = y * xs.length + x, b = a + 1, d = a + xs.length, c = d + 1;
      if (gridDiagonal(points, a, b, c, d)) {
        indices.push(a, b, c, a, c, d);
      } else {
        indices.push(a, b, d, b, c, d);
      }
    }
  }
  let residual = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const result = triangleError(field, indices[i], indices[i + 1], indices[i + 2], points);
    residual = Math.max(residual, result.error);
  }
  return { points, indices, residual, description };
}

function adaptiveGrid(field, tolerance, budget) {
  const xs = [0, field.width], ys = [0, field.height];
  const cache = new Map();
  function cell(x0, x1, y0, y1) {
    const key = field.point(x0, y0) * field.values.length + field.point(x1, y1);
    let result = cache.get(key);
    if (result) return result;
    const points = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(([x, y]) => [x, y, field.at(x, y)]);
    const faces = gridDiagonal(points, 0, 1, 2, 3) ? [[0, 1, 2], [0, 2, 3]] : [[0, 1, 3], [1, 2, 3]];
    const [a, b] = faces.map(([a, b, c]) => triangleError(field, a, b, c, points));
    result = a.error >= b.error ? a : b;
    cache.set(key, result);
    return result;
  }
  let stop = 'height error reached';
  for (;;) {
    const allowX = xs.length * (ys.length - 1) * 2 <= budget;
    const allowY = ys.length * (xs.length - 1) * 2 <= budget;
    // Adding one column splits every row; adding one row splits every column.
    let worst = 0, split;
    for (let j = 1; j < ys.length; j++) {
      const y0 = ys[j - 1], y1 = ys[j];
      for (let i = 1; i < xs.length; i++) {
        const x0 = xs[i - 1], x1 = xs[i];
        const { error, candidate } = cell(x0, x1, y0, y1);
        if (error <= worst) continue;
        worst = error;
        split = { i, j, x0, x1, y0, y1, x: field.x(candidate), y: field.y(candidate) };
      }
    }
    if (worst <= tolerance) break;
    const { i, j, x0, x1, y0, y1, x, y } = split;
    const cutX = allowX && x0 < x && x < x1;
    const cutY = allowY && y0 < y && y < y1;
    if (!cutX && !cutY) {
      stop = 'triangle budget reached';
      break;
    }
    const xError = cutX ? Math.max(cell(x0, x, y0, y1).error, cell(x, x1, y0, y1).error) : Infinity;
    const yError = cutY ? Math.max(cell(x0, x1, y0, y).error, cell(x0, x1, y, y1).error) : Infinity;
    if (xError < yError || (xError === yError && ys.length <= xs.length)) xs.splice(i, 0, x);
    else ys.splice(j, 0, y);
  }
  return meshGrid(field, xs, ys, field.at, `Axis-aligned grid · ${stop}`);
}

function fitStrips(field, tolerance, budget) {
  for (const horizontal of [true, false]) {
    const across = horizontal ? field.width : field.height, along = horizontal ? field.height : field.width;
    if (across < 8 || along < 32) continue;
    const height = (i, j) => horizontal ? field.at(i, j) : field.at(j, i);
    const profile = [], histogram = new Uint32Array(256);
    for (let i = 0; i < across; i++) {
      histogram.fill(0);
      for (let j = 0; j < along; j++) histogram[height(i, j)]++;
      let lo, count = 0;
      for (let sample = 0; sample < 256; sample++) {
        count += histogram[sample];
        if (lo === undefined && count > Math.floor((along - 1) / 2)) lo = sample;
        if (count > Math.floor(along / 2)) {
          profile.push((lo + sample) / 2);
          break;
        }
      }
    }
    const sorted = [...profile].sort((a, b) => a - b);
    const contrast = sorted[Math.floor((across - 1) * 0.95)] - sorted[Math.floor((across - 1) * 0.05)];
    if (contrast < 12) continue;
    profile.push(profile[0]);
    const knots = [0, across], pending = [[0, across]], fitError = Math.min(tolerance * 0.2, 8);
    const fit = (a, b, x) => profile[a] + (profile[b] - profile[a]) * (x - a) / (b - a);
    while (pending.length && (knots.length - 1) * 2 <= budget) {
      const [a, b] = pending.pop();
      let best = fitError, at;
      for (let i = a + 1; i < b; i++) {
        const error = Math.abs(profile[i] - fit(a, b, i));
        if (error > best + 1e-8) { best = error; at = i; }
      }
      if (at === undefined) continue;
      knots.push(at);
      pending.push([a, at], [at, b]);
    }
    if (knots.length < 4 || (knots.length - 1) * 2 > budget) continue;
    knots.sort((a, b) => a - b);

    const outliers = [0, 0, 0, 0], limit = Math.min(contrast * 0.4, 0.12 * 255);
    for (let k = 0; k < knots.length - 1; k++) {
      const [a, b] = [knots[k], knots[k + 1]];
      for (let i = a; i < b; i++) {
        const target = fit(a, b, i);
        for (let j = 0; j < along; j++) {
          if (Math.abs(height(i, j) - target) > limit) outliers[Math.floor(j * 4 / along)]++;
        }
      }
    }
    if (outliers.some((count, i) => count * 10 > across * (Math.ceil((i + 1) * along / 4) - Math.ceil(i * along / 4)))) continue;
    return horizontal ? meshGrid(field, knots, [0, along], x => profile[x], 'Straight strips · fitted along V') :
      meshGrid(field, [0, along], knots, (_, y) => profile[y], 'Straight strips · fitted along U');
  }
  const mesh = adaptiveTriangles(field, tolerance, budget);
  mesh.description = `Straight strips fallback · ${mesh.description}`;
  return mesh;
}

function pack(field, mesh, repeats, elapsed) {
  const { width, height, samples } = field;
  const tileCount = repeats * repeats;
  const vertexOffset = (40 + samples.length + 3) & ~3;
  const indexOffset = vertexOffset + mesh.points.length * tileCount * 20;
  const buffer = new ArrayBuffer(indexOffset + mesh.indices.length * tileCount * 4);
  const header = new DataView(buffer);
  [0x314d4d48, width, height, mesh.indices.length / 3, mesh.indices.length * tileCount / 3,
    mesh.points.length * tileCount, mesh.indices.length * tileCount, 0, elapsed * 1000]
    .forEach((value, index) => header.setUint32(index * 4, value, true));
  header.setFloat32(36, mesh.residual / 255, true);
  new Uint8Array(buffer, 40, samples.length).set(samples);
  const vertices = new Float32Array(buffer, vertexOffset, mesh.points.length * tileCount * 5);
  const indices = new Uint32Array(buffer, indexOffset);
  const size = Math.max(width, height);
  const relief = 0.03 * (width + height) / size;
  let offset = 0, index = 0;
  for (let v = 0; v < repeats; v++) {
    for (let u = 0; u < repeats; u++) {
      const first = offset / 5;
      for (const [x, y, h] of mesh.points) {
        vertices[offset++] = (x + (u - repeats / 2) * width) / size;
        vertices[offset++] = relief * (h / 255 - 0.5);
        vertices[offset++] = (y + (v - repeats / 2) * height) / size;
        vertices[offset++] = x / width + u;
        vertices[offset++] = y / height + v;
      }
      for (let i = 0; i < mesh.indices.length; i += 3) {
        indices[index++] = first + mesh.indices[i];
        indices[index++] = first + mesh.indices[i + 2];
        indices[index++] = first + mesh.indices[i + 1];
      }
    }
  }
  return buffer;
}

let cachedSource, cachedImage;
self.onmessage = async ({ data }) => {
  try {
    const started = performance.now();
    const { source, settings } = data;
    if (source.id !== cachedSource) {
      cachedImage = await decode(source);
      cachedSource = source.id;
    }
    const prepared = prepare(cachedImage, Number(settings.size), settings.channel);
    const radius = Number(settings.radius);
    if (radius) prepared.samples = bilateral(prepared, radius, Number(settings.sigma));
    const meshers = [adaptiveTriangles, adaptiveGrid, fitStrips];
    const mesh = meshers[settings.algorithm](makeField(prepared), Number(settings.tolerance) * 255, Number(settings.budget));
    const buffer = pack(prepared, mesh, Number(settings.repeats), performance.now() - started);
    self.postMessage({ buffer, description: mesh.description }, [buffer]);
  } catch (error) {
    self.postMessage({ error: error.message });
  }
};
