import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";

export type ShadeMode = "solid" | "wire" | "both" | "xray";
export type ViewName = "iso" | "front" | "side" | "top" | "bottom";
export type ClipAxis = "off" | "x" | "y" | "z";

export class Viewport {
  readonly renderer: THREE.WebGLRenderer;
  readonly scene = new THREE.Scene();
  readonly camera: THREE.PerspectiveCamera;
  readonly controls: OrbitControls;
  private solid: THREE.Mesh | null = null;
  private wire: THREE.LineSegments | null = null;
  private shade: ShadeMode = "solid";
  private clipAxis: ClipAxis = "off";
  private clipT = 0.5;
  private readonly clipPlane = new THREE.Plane(new THREE.Vector3(1, 0, 0), 0);
  private bounds = new THREE.Box3(new THREE.Vector3(-40, -40, 0), new THREE.Vector3(40, 40, 60));

  constructor(private readonly host: HTMLElement) {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, alpha: false });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.localClippingEnabled = true;
    this.renderer.setClearColor(0x0c1015, 1);
    host.appendChild(this.renderer.domElement);

    this.camera = new THREE.PerspectiveCamera(42, 1, 0.1, 4000);
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.08;

    this.scene.add(new THREE.HemisphereLight(0xf4f7fb, 0x3a414c, 1.05));
    const key = new THREE.DirectionalLight(0xfff6ea, 1.55);
    key.position.set(80, -40, 120);
    this.scene.add(key);
    const fill = new THREE.DirectionalLight(0xb7d4ea, 0.7);
    fill.position.set(-70, 50, 40);
    this.scene.add(fill);
    const rim = new THREE.DirectionalLight(0xffffff, 0.35);
    rim.position.set(10, 80, -30);
    this.scene.add(rim);

    const grid = new THREE.GridHelper(200, 20, 0x3a4a5c, 0x243140);
    grid.rotation.x = Math.PI / 2;
    this.scene.add(grid);
    this.scene.add(new THREE.AxesHelper(36));

    this.setView("iso");
    this.resize();
    window.addEventListener("resize", () => this.resize());
    const tick = () => {
      this.controls.update();
      this.renderer.render(this.scene, this.camera);
      requestAnimationFrame(tick);
    };
    tick();
  }

  setMesh(positions: Float32Array, indices: Uint32Array, _normals: Float32Array): void {
    this.clearMesh();
    if (positions.length === 0 || indices.length === 0) return;

    const geometry = shadedGeometry(positions, indices);
    geometry.computeBoundingBox();
    if (geometry.boundingBox) this.bounds.copy(geometry.boundingBox);

    const indexed = new THREE.BufferGeometry();
    indexed.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    indexed.setIndex(new THREE.BufferAttribute(indices, 1));

    const material = new THREE.MeshStandardMaterial({
      color: 0xe4e8ec,
      metalness: 0.62,
      roughness: 0.28,
      side: THREE.DoubleSide,
      flatShading: false,
      clippingPlanes: [],
    });
    this.solid = new THREE.Mesh(geometry, material);
    this.scene.add(this.solid);

    const edges = new THREE.EdgesGeometry(indexed, 28);
    indexed.dispose();
    this.wire = new THREE.LineSegments(
      edges,
      new THREE.LineBasicMaterial({ color: 0x1b242e, clippingPlanes: [] }),
    );
    this.scene.add(this.wire);
    this.applyShade();
    this.applyClip();
  }

  setShade(mode: ShadeMode): void {
    this.shade = mode;
    this.applyShade();
  }

  setClip(axis: ClipAxis, t: number): void {
    this.clipAxis = axis;
    this.clipT = t;
    this.applyClip();
  }

  setView(name: ViewName): void {
    const c = this.bounds.getCenter(new THREE.Vector3());
    const size = this.bounds.getSize(new THREE.Vector3()).length() || 80;
    const d = size * 1.35;
    const target = c.clone();
    const pos = c.clone();
    if (name === "iso") pos.add(new THREE.Vector3(d * 0.75, -d * 0.85, d * 0.55));
    if (name === "front") pos.add(new THREE.Vector3(0, -d, 0));
    if (name === "side") pos.add(new THREE.Vector3(d, 0, 0));
    if (name === "top") pos.add(new THREE.Vector3(0, 0, d));
    if (name === "bottom") pos.add(new THREE.Vector3(0, 0, -d));
    this.camera.up.set(0, 0, 1);
    if (name === "top" || name === "bottom") this.camera.up.set(0, 1, 0);
    this.camera.position.copy(pos);
    this.controls.target.copy(target);
    this.controls.update();
  }

  resetView(): void {
    this.setView("iso");
  }

  private applyShade(): void {
    if (!this.solid || !this.wire) return;
    const mat = this.solid.material as THREE.MeshStandardMaterial;
    mat.transparent = this.shade === "xray";
    mat.opacity = this.shade === "xray" ? 0.38 : 1;
    mat.depthWrite = this.shade !== "xray";
    mat.wireframe = false;
    this.solid.visible = this.shade !== "wire";
    this.wire.visible = this.shade === "wire" || this.shade === "both" || this.shade === "xray";
    const wireMat = this.wire.material as THREE.LineBasicMaterial;
    wireMat.color.set(this.shade === "wire" ? 0xd7a15a : 0x24303c);
  }

  private applyClip(): void {
    const planes: THREE.Plane[] = [];
    if (this.clipAxis !== "off") {
      const min = this.bounds.min;
      const max = this.bounds.max;
      const axis = this.clipAxis;
      const a = axis === "x" ? min.x : axis === "y" ? min.y : min.z;
      const b = axis === "x" ? max.x : axis === "y" ? max.y : max.z;
      const cut = a + (b - a) * this.clipT;
      const normal =
        axis === "x"
          ? new THREE.Vector3(-1, 0, 0)
          : axis === "y"
            ? new THREE.Vector3(0, -1, 0)
            : new THREE.Vector3(0, 0, -1);
      this.clipPlane.set(normal, cut);
      planes.push(this.clipPlane);
    }
    if (this.solid) {
      (this.solid.material as THREE.Material).clippingPlanes = planes;
    }
    if (this.wire) {
      (this.wire.material as THREE.Material).clippingPlanes = planes;
    }
  }

  private clearMesh(): void {
    if (this.solid) {
      this.scene.remove(this.solid);
      this.solid.geometry.dispose();
      (this.solid.material as THREE.Material).dispose();
      this.solid = null;
    }
    if (this.wire) {
      this.scene.remove(this.wire);
      this.wire.geometry.dispose();
      (this.wire.material as THREE.Material).dispose();
      this.wire = null;
    }
  }

  private resize(): void {
    const w = this.host.clientWidth || 1;
    const h = this.host.clientHeight || 1;
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(w, h, false);
  }
}

function shadedGeometry(positions: Float32Array, indices: Uint32Array): THREE.BufferGeometry {
  const triCount = indices.length / 3;
  const face = new Float32Array(triCount * 3);
  const vertTris: number[][] = Array.from({ length: positions.length / 3 }, () => []);

  for (let t = 0; t < triCount; t++) {
    const ia = indices[t * 3];
    const ib = indices[t * 3 + 1];
    const ic = indices[t * 3 + 2];
    vertTris[ia].push(t);
    vertTris[ib].push(t);
    vertTris[ic].push(t);
    const ax = positions[ia * 3];
    const ay = positions[ia * 3 + 1];
    const az = positions[ia * 3 + 2];
    const ux = positions[ib * 3] - ax;
    const uy = positions[ib * 3 + 1] - ay;
    const uz = positions[ib * 3 + 2] - az;
    const vx = positions[ic * 3] - ax;
    const vy = positions[ic * 3 + 1] - ay;
    const vz = positions[ic * 3 + 2] - az;
    let nx = uy * vz - uz * vy;
    let ny = uz * vx - ux * vz;
    let nz = ux * vy - uy * vx;
    const len = Math.hypot(nx, ny, nz) || 1;
    face[t * 3] = nx / len;
    face[t * 3 + 1] = ny / len;
    face[t * 3 + 2] = nz / len;
  }

  const outPos = new Float32Array(triCount * 9);
  const outNrm = new Float32Array(triCount * 9);
  const cosLimit = Math.cos((42 * Math.PI) / 180);

  for (let t = 0; t < triCount; t++) {
    for (let k = 0; k < 3; k++) {
      const vi = indices[t * 3 + k];
      let nx = 0;
      let ny = 0;
      let nz = 0;
      for (const u of vertTris[vi]) {
        const dot =
          face[t * 3] * face[u * 3] +
          face[t * 3 + 1] * face[u * 3 + 1] +
          face[t * 3 + 2] * face[u * 3 + 2];
        if (dot >= cosLimit) {
          nx += face[u * 3];
          ny += face[u * 3 + 1];
          nz += face[u * 3 + 2];
        }
      }
      const len = Math.hypot(nx, ny, nz) || 1;
      const o = t * 9 + k * 3;
      outPos[o] = positions[vi * 3];
      outPos[o + 1] = positions[vi * 3 + 1];
      outPos[o + 2] = positions[vi * 3 + 2];
      outNrm[o] = nx / len;
      outNrm[o + 1] = ny / len;
      outNrm[o + 2] = nz / len;
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(outPos, 3));
  geometry.setAttribute("normal", new THREE.BufferAttribute(outNrm, 3));
  return geometry;
}
