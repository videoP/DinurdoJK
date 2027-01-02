// Use the same Three.js and OrbitControls modules as the benchmark, including on file: URLs.
async function preview(hosts) {
  const url=code=>URL.createObjectURL(new Blob([code],{type:'text/javascript'}));
  const three=url(document.getElementById('three-source').textContent);
  const orbit=url(document.getElementById('orbit-source').textContent.replace("from 'three'",`from '${three}'`));
  let THREE, OrbitControls;
  try {
    [THREE,{OrbitControls}]=await Promise.all([import(three),import(orbit)]);
  } finally {
    URL.revokeObjectURL(three);
    URL.revokeObjectURL(orbit);
  }
  const camera = new THREE.PerspectiveCamera(37, 1, 0.005, 100);
  const target = new THREE.Vector3();
  const panes = hosts.map(host => {
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    host.append(renderer.domElement);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.minDistance = 0.08;
    controls.maxDistance = 12;
    controls.target = target;
    const scene = new THREE.Scene();
    const sun = new THREE.DirectionalLight(0xffead7, 3);
    const surface = new THREE.MeshStandardMaterial({
      color: 0x99b2c6, flatShading: true, side: THREE.DoubleSide,
      polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1,
    });
    const lines = new THREE.LineBasicMaterial({ color: 0x0b1522, transparent: true, opacity: 0.68 });
    const tile = new THREE.Group();
    scene.add(tile, sun, new THREE.HemisphereLight(0xe7f6ff, 0x41445a, 1.45));
    return { renderer, scene, tile, surface, lines, controls, sun, host };
  });
  function draw() {
    for (const { renderer, scene, host } of panes) {
      if (!host.clientWidth || !host.clientHeight) continue;
      camera.aspect = host.clientWidth/host.clientHeight;
      camera.updateProjectionMatrix();
      renderer.render(scene, camera);
    }
  }
  function reset(top = false) {
    target.set(0, 0, 0);
    camera.position.set(...(top ? [0, 1.68, 0.0001] : [0.89, 1.05, 1.48]));
    panes[0].controls.update();
    draw();
  }
  for (const { controls, host, renderer } of panes) {
    controls.addEventListener('change', draw);
    new ResizeObserver(() => {
      renderer.setSize(host.clientWidth, host.clientHeight, false);
      draw();
    }).observe(host);
  }
  reset();
  return {
    reset,
    set(meshes) {
      panes.forEach(({ tile, surface, lines }, i) => {
        for (const obj of tile.children) obj.geometry.dispose();
        tile.clear();
        const { vertices, indices } = meshes[i];
        const geometry = new THREE.BufferGeometry();
        const data = new THREE.InterleavedBuffer(vertices, 5);
        geometry.setAttribute('position', new THREE.InterleavedBufferAttribute(data, 3, 0));
        geometry.setIndex(new THREE.BufferAttribute(indices, 1));
        geometry.computeVertexNormals();
        tile.add(new THREE.Mesh(geometry, surface),
          new THREE.LineSegments(new THREE.WireframeGeometry(geometry), lines));
      });
    },
    update(wire, gain, azimuth) {
      for (const { tile, sun } of panes) {
        if (tile.children.length) tile.children[1].visible = wire;
        tile.scale.y = gain;
        sun.position.set(Math.cos(azimuth), 0.55, Math.sin(azimuth));
      }
      draw();
    },
  };
}
