import * as THREE from 'three';
import { OrbitControls } from '/vendor/OrbitControls.js';

const get = id => document.getElementById(id);
const viewport = get('viewport');
const canvas = get('heightmap');
const context = canvas.getContext('2d');
const numberFormat = new Intl.NumberFormat();
const algorithms = ['Upstream HMM', 'Simplify projected mesh', 'Straight strips / bevels',
  'Feature-aligned contours', 'Regularized shapes', 'Primitive prior'];
const stopNames = ['error threshold', 'triangle budget', 'exact representation', 'invalid input',
  'constrained bevels', 'fitted strips', 'feature-aligned', 'regularized shapes', 'primitive prior',
  'filtered upstream fallback'];

function status(message, error = false) {
  get('status').textContent = message;
  get('status').classList.toggle('error', error);
}

function makePreview() {
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.setClearColor(0, 0);
  viewport.append(renderer.domElement);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(40, 1, 0.005, 150);
  const orbit = new OrbitControls(camera, renderer.domElement);
  orbit.minDistance = 0.1;
  orbit.maxDistance = 60;

  scene.add(new THREE.HemisphereLight(0xe5f4ff, 0x48555f, 1.65));
  const light = new THREE.DirectionalLight(0xffeddb, 3.0);
  light.position.set(-2, 1.8, 0.6);
  scene.add(light);
  const grid = new THREE.GridHelper(24, 48, 0x3e5059, 0x29353a);
  grid.material.transparent = true;
  grid.material.opacity = 0.65;
  scene.add(grid);

  const object = new THREE.Group();
  const surface = new THREE.MeshStandardMaterial({ color: 0x94a9b2, roughness: 0.78,
    side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 });
  const lineMaterial = new THREE.LineBasicMaterial({ color: 0x203842, transparent: true, opacity: 0.62 });
  const heightTexture = new THREE.CanvasTexture(canvas);
  heightTexture.flipY = false;
  heightTexture.wrapS = heightTexture.wrapT = THREE.RepeatWrapping;
  heightTexture.colorSpace = THREE.SRGBColorSpace;
  scene.add(object);
  let solid, wire;

  function draw() {
    renderer.render(scene, camera);
  }

  function reset() {
    const bounds = new THREE.Box3().setFromObject(object);
    const size = bounds.isEmpty() ? new THREE.Vector3(1, 0, 1) : bounds.getSize(new THREE.Vector3());
    const distance = Math.max(size.x, size.z, 0.3) * (1.8 / Math.min(1, camera.aspect));
    orbit.target.set(0, 0, 0);
    camera.position.set(distance * 0.59, distance * 0.58, distance * 0.70);
    orbit.update();
    draw();
  }

  function updateView() {
    const exaggeration = Number(get('height').value);
    get('height-value').value = `${exaggeration}×`;
    object.scale.y = Math.max(exaggeration, 0.0001);
    grid.position.y = -0.18 * Math.max(exaggeration, 1);
    if (wire) wire.visible = get('wireframe').checked;
    const showTexture = get('height-overlay').checked;
    surface.color.set(showTexture ? 0xffffff : 0x94a9b2);
    surface.map = showTexture ? heightTexture : null;
    surface.needsUpdate = true;
    draw();
  }

  function setMesh(vertices, indices, reframe) {
    if (solid) {
      object.remove(solid, wire);
      solid.geometry.dispose();
      wire.geometry.dispose();
    }
    const data = new THREE.InterleavedBuffer(vertices, 5);
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.InterleavedBufferAttribute(data, 3, 0));
    geometry.setAttribute('uv', new THREE.InterleavedBufferAttribute(data, 2, 3));
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    geometry.computeVertexNormals();
    solid = new THREE.Mesh(geometry, surface);
    wire = new THREE.LineSegments(new THREE.WireframeGeometry(geometry), lineMaterial);
    object.add(solid, wire);
    heightTexture.needsUpdate = true;
    updateView();
    if (reframe) reset();
  }

  new ResizeObserver(() => {
    const { clientWidth: width, clientHeight: height } = viewport;
    if (!width || !height) return;
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    renderer.setSize(width, height, false);
    if (!solid) reset();
    else draw();
  }).observe(viewport);
  orbit.addEventListener('change', draw);
  get('reset').addEventListener('click', reset);
  for (const id of ['wireframe', 'height-overlay', 'height']) {
    get(id).addEventListener('input', updateView);
  }
  return { setMesh };
}

function showHeightmap(width, height, samples) {
  canvas.width = width;
  canvas.height = height;
  const image = context.createImageData(width, height);
  samples.forEach((value, index) => {
    const offset = index * 4;
    image.data[offset] = image.data[offset + 1] = image.data[offset + 2] = value;
    image.data[offset + 3] = 255;
  });
  context.putImageData(image, 0, 0);
}

async function readResponse(response) {
  if (!response.ok) {
    const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
    const message = [...doc.querySelectorAll('p')].find(p => p.textContent.startsWith('Message: '));
    throw new Error(message?.textContent.slice(9) || `Request failed (${response.status})`);
  }
  return response;
}

function displayMesh(preview, buffer, name, algorithm, reframe, description) {
  const view = new DataView(buffer);
  const [magic, width, height, sourceTris, before, vertexCount, indexCount, stop, elapsed] =
    Array.from({ length: 9 }, (_, i) => view.getUint32(i * 4, true));
  if (magic !== 0x314d4d48) throw new Error('Unexpected mesh response.');
  const vertexOffset = (40 + width * height + 3) & ~3;
  const indexOffset = vertexOffset + vertexCount * 20;
  if (buffer.byteLength !== indexOffset + indexCount * 4) throw new Error('Incomplete mesh response.');
  showHeightmap(width, height, new Uint8Array(buffer, 40, width * height));
  preview.setMesh(new Float32Array(buffer, vertexOffset, vertexCount * 5),
    new Uint32Array(buffer, indexOffset, indexCount), reframe);

  const after = indexCount / 3;
  get('filename').textContent = name;
  get('dimensions').textContent = `${width} × ${height} prepared heightmap`;
  get('source-count').textContent = numberFormat.format(sourceTris);
  get('output-count').textContent = numberFormat.format(after);
  get('residual').textContent = view.getFloat32(36, true).toFixed(3);
  get('elapsed').textContent = `${numberFormat.format(Math.round(elapsed / 1000))} ms`;
  if (description) status(description);
  else if (algorithm === '2' && stop < 4) status(`Mode 2 fell back to upstream HMM · ${stopNames[stop]}`);
  else if (Number(algorithm) >= 3 && stop < 4) status(`${algorithms[algorithm]} · upstream fallback · ${stopNames[stop]}`);
  else if (algorithm === '1') status(`${algorithms[1]} · ${numberFormat.format(before)} → ${numberFormat.format(after)} triangles`);
  else status(`${algorithms[algorithm]} · ${stopNames[stop]}`);
}

function start(preview, browserBackend) {
  const samples = browserBackend?.samples ?? {
    demo: { name: 'Demo ribs', channel: 'red' },
    ribs: { name: 'qt_wall_insets.jpg', channel: 'rend2' },
    crate: { name: 'crate2_lid_nh.tga', channel: 'alpha' },
  };
  const settings = ['algorithm', 'channel', 'tolerance', 'budget', 'size', 'repeats', 'radius', 'sigma'];
  let texture, lastFramed, lastRepeats, timer, running = false, version = 0, inputVersion = 0;

  function queue() {
    version++;
    clearTimeout(timer);
    timer = setTimeout(build, 150);
  }

  async function build() {
    if (!texture || running) return;
    const invalid = settings.map(get).find(field => !field.checkValidity());
    if (invalid) {
      status(`${invalid.labels[0].textContent.trim()} · ${invalid.validationMessage}`, true);
      return;
    }
    const request = version;
    const source = texture;
    const params = new URLSearchParams(settings.map(id => [id, get(id).value]));
    if (!get('bilateral').checked) {
      params.set('radius', '0');
      params.delete('sigma');
    }
    if (source.name.toLowerCase().endsWith('.tga')) params.set('format', 'tga');
    running = true;
    status(`Meshing ${source.name}…`);
    try {
      let data, description;
      if (browserBackend) {
        ({ buffer: data, description } = await browserBackend.mesh(source, params));
      } else {
        const response = await readResponse(await fetch(`/mesh?${params}`, {
          method: 'POST', body: source.blob, headers: { 'Content-Type': 'application/octet-stream' },
        }));
        data = await response.arrayBuffer();
      }
      if (version === request) {
        const repeats = params.get('repeats');
        displayMesh(preview, data, source.name, params.get('algorithm'), lastFramed !== source || lastRepeats !== repeats, description);
        lastFramed = source;
        lastRepeats = repeats;
      }
    } catch (error) {
      if (version === request) status(error.message, true);
    } finally {
      running = false;
      if (version !== request) queue();
    }
  }

  async function loadSample(key) {
    const request = ++inputVersion;
    status(`Loading ${samples[key].name}…`);
    try {
      const blob = browserBackend ? await browserBackend.sample(key) :
        await (await readResponse(await fetch(`/sample/${key}`))).blob();
      if (inputVersion !== request) return;
      texture = { blob, name: samples[key].name };
      get('channel').value = samples[key].channel;
      queue();
    } catch (error) {
      if (inputVersion === request) status(error.message, true);
    }
  }

  function upload(file) {
    if (!file) return;
    if (file.size > 32 * 1024 * 1024) return status('Choose an image under 32 MiB.', true);
    inputVersion++;
    texture = { blob: file, name: file.name };
    get('channel').value = /_nh\.[^.]+$/i.test(file.name) ? 'alpha' : 'red';
    queue();
  }

  for (const id of settings) get(id).addEventListener('input', queue);
  get('rebuild').addEventListener('click', queue);
  get('bilateral').addEventListener('change', event => {
    get('filter-settings').disabled = !event.target.checked;
    queue();
  });
  for (const button of document.querySelectorAll('[data-sample]')) {
    button.addEventListener('click', () => loadSample(button.dataset.sample));
  }
  get('file').addEventListener('change', event => {
    upload(event.target.files[0]);
    event.target.value = '';
  });
  const drop = get('drop');
  drop.addEventListener('dragover', event => {
    event.preventDefault();
    drop.classList.add('drag');
  });
  drop.addEventListener('dragleave', () => drop.classList.remove('drag'));
  drop.addEventListener('drop', event => {
    event.preventDefault();
    drop.classList.remove('drag');
    upload(event.dataTransfer.files[0]);
  });
  loadSample(browserBackend?.defaultSample ?? 'demo');
}

try {
  start(makePreview(), globalThis.hmmBrowserBackend);
} catch (error) {
  status(`Could not start WebGL preview. ${error.message}`, true);
}
