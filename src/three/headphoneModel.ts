// Procedural 3D WH-1000XM4 model (MIT, adapted from Open Headphones Connect).
// Hanger plate is intentionally blank (no Sony wordmark).

import * as THREE from "three";
import type { Finish } from "../types";

const rad = (degrees: number) => (degrees * Math.PI) / 180;
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const smooth = (t: number) => {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
};

interface Ring {
  p: THREE.Vector3;
  n: THREE.Vector3;
  b: THREE.Vector3;
  halfWidth: number;
  halfThickness: number;
}

function roundEnds(rings: Ring[]): Ring[] {
  const nose = (end: Ring, next: Ring): Ring[] => {
    const along = end.p.clone().sub(next.p).normalize();
    const extra: Ring[] = [];
    for (let j = 1; j <= 6; j++) {
      const angle = (j / 6) * (Math.PI / 2);
      const shrink = end.halfThickness * (1 - Math.cos(angle));
      extra.push({
        ...end,
        p: end.p.clone().addScaledVector(along, end.halfThickness * Math.sin(angle)),
        halfWidth: Math.max(0.01, end.halfWidth - shrink),
        halfThickness: Math.max(0.01, end.halfThickness - shrink),
      });
    }
    return extra;
  };
  const last = rings.length - 1;
  return [
    ...nose(rings[0], rings[1]).reverse(),
    ...rings,
    ...nose(rings[last], rings[last - 1]),
  ];
}

function sweep(rings: Ring[], around = 32, squareness = 4): THREE.BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  const power = 2 / squareness;
  for (const ring of rings) {
    for (let k = 0; k < around; k++) {
      const angle = (k / around) * Math.PI * 2;
      const c = Math.cos(angle);
      const s = Math.sin(angle);
      const x = ring.halfWidth * Math.sign(c) * Math.abs(c) ** power;
      const y = ring.halfThickness * Math.sign(s) * Math.abs(s) ** power;
      positions.push(
        ring.p.x + ring.b.x * x + ring.n.x * y,
        ring.p.y + ring.b.y * x + ring.n.y * y,
        ring.p.z + ring.b.z * x + ring.n.z * y,
      );
    }
  }
  for (let i = 0; i < rings.length - 1; i++) {
    for (let k = 0; k < around; k++) {
      const a = i * around + k;
      const b = i * around + ((k + 1) % around);
      indices.push(a, a + around, b, b, a + around, b + around);
    }
  }
  for (const [ring, flip] of [
    [0, false],
    [rings.length - 1, true],
  ] as const) {
    const centre = positions.length / 3;
    positions.push(rings[ring].p.x, rings[ring].p.y, rings[ring].p.z);
    for (let k = 0; k < around; k++) {
      const a = ring * around + k;
      const b = ring * around + ((k + 1) % around);
      if (flip) indices.push(centre, a, b);
      else indices.push(centre, b, a);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

const Z = new THREE.Vector3(0, 0, 1);

const BAND_RX = 9.0;
const BAND_RY = 9.3;
const BAND_Y = 6.0;
const CUSHION_END = rad(51);
const COLLAR_END = rad(58);
const ARM_END = rad(95);

function bandRing(
  phi: number,
  inset: number,
  halfWidth: number,
  halfThickness: number,
): Ring {
  const a = Math.PI / 2 - phi;
  const tangent = new THREE.Vector3(
    -BAND_RX * Math.sin(a),
    BAND_RY * Math.cos(a),
    0,
  ).normalize();
  const outward = new THREE.Vector3(tangent.y, -tangent.x, 0);
  return {
    p: new THREE.Vector3(
      BAND_RX * Math.cos(a),
      BAND_Y + BAND_RY * Math.sin(a),
      0,
    ).addScaledVector(outward, -inset),
    n: outward,
    b: Z,
    halfWidth,
    halfThickness,
  };
}

function crownCushion(): THREE.BufferGeometry {
  const rings: Ring[] = [];
  const steps = 64;
  for (let i = 0; i <= steps; i++) {
    const phi = mix(-CUSHION_END, CUSHION_END, i / steps);
    const fullness = 1 - 0.14 * (Math.abs(phi) / CUSHION_END) ** 2;
    rings.push(bandRing(phi, 0.36, 1.8 * fullness, 0.68 * fullness));
  }
  return sweep(rings, 40, 3.2);
}

function collar(): THREE.BufferGeometry {
  const rings: Ring[] = [];
  for (let i = 0; i <= 6; i++) {
    rings.push(bandRing(mix(CUSHION_END - rad(0.6), COLLAR_END, i / 6), 0.2, 1.62, 0.5));
  }
  return sweep(rings, 40, 7);
}

function arm(): THREE.BufferGeometry {
  const rings: Ring[] = [];
  const steps = 30;
  for (let i = 0; i <= steps; i++) {
    const u = i / steps;
    const phi = mix(COLLAR_END - rad(0.6), ARM_END, u);
    rings.push(bandRing(phi, 0.06, mix(1.5, 1.42, u), mix(0.36, 0.32, u)));
  }
  return sweep(rings, 36, 6);
}

function hinge(): THREE.BufferGeometry {
  const rings: Ring[] = [];
  for (let i = 0; i <= 8; i++) {
    const u = i / 8;
    rings.push(
      bandRing(
        mix(ARM_END - rad(1.5), ARM_END + rad(6), u),
        0.02,
        1.46,
        0.3 + 0.16 * Math.sin(Math.PI * u),
      ),
    );
  }
  return sweep(roundEnds(rings), 36, 5);
}

const CUP_RY = 4.85;
const CUP_RZ = 4.35;
const CUP_DEPTH = 2.45;
const DISC_Y = -0.62;
const DISC_RY = 3.36;
const DISC_RZ = 3.3;

const egg = (sine: number) => 1 - 0.09 * smooth(sine);

function outline(degrees: number, f = 1): [number, number] {
  const a = rad(degrees);
  const sine = Math.sin(a);
  return [f * CUP_RZ * Math.cos(a) * egg(sine), f * CUP_RY * sine];
}

function housing(): THREE.BufferGeometry {
  const d = CUP_DEPTH;
  const profile = new THREE.SplineCurve([
    new THREE.Vector2(0, d),
    new THREE.Vector2(0.6, d),
    new THREE.Vector2(0.8, d * 0.975),
    new THREE.Vector2(0.93, d * 0.86),
    new THREE.Vector2(0.99, d * 0.62),
    new THREE.Vector2(1.0, d * 0.3),
    new THREE.Vector2(0.985, 0.04),
    new THREE.Vector2(0.93, -0.1),
  ]).getPoints(56);
  profile[0].x = 0;
  const geometry = new THREE.LatheGeometry(profile, 88);
  geometry.rotateZ(-Math.PI / 2);
  const position = geometry.getAttribute("position");
  for (let i = 0; i < position.count; i++) {
    const y = position.getY(i);
    const z = position.getZ(i);
    const sine = Math.max(0, y);
    position.setY(i, y * CUP_RY);
    position.setZ(i, z * CUP_RZ * egg(sine));
  }
  geometry.computeVertexNormals();
  return geometry;
}

function touchDisc(): THREE.BufferGeometry {
  const profile = [
    new THREE.Vector2(0, 0.2),
    new THREE.Vector2(0.955, 0.2),
    new THREE.Vector2(0.985, 0.17),
    new THREE.Vector2(1.0, 0.1),
    new THREE.Vector2(1.0, -0.3),
  ];
  const geometry = new THREE.LatheGeometry(profile, 88);
  geometry.rotateZ(-Math.PI / 2);
  geometry.scale(1, DISC_RY, DISC_RZ);
  geometry.computeVertexNormals();
  return geometry;
}

function hanger(): THREE.BufferGeometry {
  const shape = new THREE.Shape();
  const on = (degrees: number, f: number) => {
    const [z, y] = outline(degrees, f);
    return new THREE.Vector2(-z, y);
  };
  const NECK_Y = CUP_RY + 2.1;
  const NECK_HALF = 1.55;
  const INNER = 0.83;

  shape.moveTo(-NECK_HALF, NECK_Y);
  const flare = on(52, 1);
  shape.bezierCurveTo(
    -NECK_HALF,
    NECK_Y - 1.3,
    -1.9,
    CUP_RY + 0.45,
    flare.x,
    flare.y,
  );
  for (let a = 49; a >= -30; a -= 3) shape.lineTo(on(a, 1).x, on(a, 1).y);
  const tip = on(-37, 0.9);
  const tipEnd = on(-30, INNER);
  shape.quadraticCurveTo(tip.x, tip.y, tipEnd.x, tipEnd.y);
  for (let a = -27; a <= 96; a += 3) shape.lineTo(on(a, INNER).x, on(a, INNER).y);
  const sweepMid = on(126, 0.83);
  const sweepEnd = on(152, 1);
  shape.quadraticCurveTo(sweepMid.x, sweepMid.y, sweepEnd.x, sweepEnd.y);
  for (let a = 149; a >= 128; a -= 3) shape.lineTo(on(a, 1).x, on(a, 1).y);
  shape.bezierCurveTo(1.9, CUP_RY + 0.45, NECK_HALF, NECK_Y - 1.3, NECK_HALF, NECK_Y);
  shape.closePath();

  const geometry = new THREE.ExtrudeGeometry(shape, {
    depth: 0.62,
    bevelEnabled: true,
    bevelThickness: 0.1,
    bevelSize: 0.1,
    bevelSegments: 4,
    curveSegments: 10,
  });
  geometry.rotateY(Math.PI / 2);
  geometry.translate(CUP_DEPTH - 0.52, 0, 0);
  return geometry;
}

function slot(length: number, radius: number, depth: number): THREE.BufferGeometry {
  const shape = new THREE.Shape();
  const half = length / 2 - radius;
  shape.absarc(half, 0, radius, -Math.PI / 2, Math.PI / 2, false);
  shape.absarc(-half, 0, radius, Math.PI / 2, (3 * Math.PI) / 2, false);
  shape.closePath();
  const geometry = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: false,
    curveSegments: 12,
  });
  geometry.rotateY(Math.PI / 2);
  return geometry;
}

interface Palette {
  body: number;
  cushion: number;
  cloth: number;
  collar: number;
  accent: number;
  sheen: number;
}

const PALETTES: Record<Finish, Palette> = {
  black: {
    body: 0x141617,
    cushion: 0x101112,
    cloth: 0x040405,
    collar: 0x30353a,
    accent: 0xc47a45,
    sheen: 0x4c4f52,
  },
};

const CUP_SPLAY = 0;
const CUP_AT = new THREE.Vector3(6.72, -1.6, 0);
const TOP = BAND_Y + BAND_RY + 0.3;
const BOTTOM = CUP_AT.y - CUP_RY - 0.6;

export interface HeadphoneModel {
  object: THREE.Group;
  dispose(): void;
}

export function buildHeadphones(finish: Finish): HeadphoneModel {
  const palette = PALETTES[finish] ?? PALETTES.black;
  const disposables = new Set<{ dispose(): void }>();
  const keep = <T extends { dispose(): void }>(item: T): T => (
    disposables.add(item),
    item
  );

  const side = THREE.DoubleSide;
  const body = keep(
    new THREE.MeshPhysicalMaterial({
      color: palette.body,
      roughness: 0.56,
      metalness: 0.04,
      clearcoat: 0.12,
      clearcoatRoughness: 0.7,
      side,
    }),
  );
  const disc = keep(
    new THREE.MeshPhysicalMaterial({
      color: palette.body,
      roughness: 0.4,
      metalness: 0.05,
      clearcoat: 0.2,
      clearcoatRoughness: 0.5,
      side,
    }),
  );
  const cushion = keep(
    new THREE.MeshPhysicalMaterial({
      color: palette.cushion,
      roughness: 0.68,
      sheen: 0.55,
      sheenRoughness: 0.5,
      sheenColor: new THREE.Color(palette.sheen),
      side,
    }),
  );
  const cloth = keep(
    new THREE.MeshStandardMaterial({ color: palette.cloth, roughness: 0.95, side }),
  );
  const metal = keep(
    new THREE.MeshStandardMaterial({
      color: palette.collar,
      roughness: 0.34,
      metalness: 0.9,
      side,
    }),
  );
  const accent = keep(
    new THREE.MeshStandardMaterial({
      color: palette.accent,
      roughness: 0.26,
      metalness: 1,
      side,
    }),
  );

  const mesh = (geometry: THREE.BufferGeometry, material: THREE.Material) =>
    new THREE.Mesh(keep(geometry), material);

  const root = new THREE.Group();
  root.add(mesh(crownCushion(), cushion));

  const collarGeometry = collar();
  const armGeometry = arm();
  const hingeGeometry = hinge();
  const housingGeometry = housing();
  const discGeometry = touchDisc();
  const hangerGeometry = hanger();
  const padGeometry = new THREE.TorusGeometry(1, 0.38, 32, 88).rotateY(Math.PI / 2);
  const clothGeometry = new THREE.CircleGeometry(0.72, 56).rotateY(-Math.PI / 2);
  const slotRim = slot(1.4, 0.25, 0.1);
  const slotHole = slot(1.14, 0.13, 0.12);

  for (const sideSign of [1, -1]) {
    const half = new THREE.Group();
    half.scale.x = sideSign;
    half.add(
      mesh(collarGeometry, metal),
      mesh(armGeometry, body),
      mesh(hingeGeometry, body),
    );

    const cup = new THREE.Group();
    cup.position.copy(CUP_AT);
    cup.rotation.z = CUP_SPLAY;

    const face = mesh(discGeometry, disc);
    face.position.set(CUP_DEPTH, DISC_Y, 0);

    const pad = mesh(padGeometry, cushion);
    pad.scale.set(3.4, (CUP_RY * 1.02) / 1.38, CUP_RZ / 1.38);
    pad.position.x = -1.15;

    const speaker = mesh(clothGeometry, cloth);
    speaker.scale.set(1, CUP_RY * 0.7, CUP_RZ * 0.68);
    speaker.position.x = -1.0;

    const port = new THREE.Group();
    port.position.set(CUP_DEPTH - 0.02, DISC_Y + DISC_RY + 0.5, 0.75);
    port.rotation.x = rad(-10);
    port.add(mesh(slotRim, accent), mesh(slotHole, cloth));

    // Hanger plate stays blank (no Sony logo).
    cup.add(
      mesh(housingGeometry, body),
      mesh(hangerGeometry, body),
      face,
      pad,
      speaker,
      port,
    );
    half.add(cup);
    root.add(half);
  }

  root.position.y = -(TOP + BOTTOM) / 2;
  const object = new THREE.Group();
  object.add(root);

  return { object, dispose: () => disposables.forEach((item) => item.dispose()) };
}
