import { useEffect, useLayoutEffect, useRef, useState } from "react";
import * as THREE from "three";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { backend } from "../backend";
import type { Finish } from "../types";
import { buildHeadphones, type HeadphoneModel } from "./headphoneModel";

export const SETTLE_MS = 1700;

const REST_YAW = 0.62;
const REST_PITCH = 0.06;
const FILL_HEIGHT = 0.66;
const FILL_WIDTH = 0.74;
const CANVAS_WIDTH = 240;
const CANVAS_HEIGHT = 224;
const FIELD_OF_VIEW = 24;
const SPIN = Math.PI * 1.35;

const easeOutQuint = (t: number) => 1 - (1 - t) ** 5;
const easeOutBack = (t: number) => 1 + 2.2 * (t - 1) ** 3 + 1.2 * (t - 1) ** 2;
const clamp01 = (t: number) => Math.min(1, Math.max(0, t));

interface Stage {
  key: string;
  canvas: HTMLCanvasElement;
  fit(width: number, height: number): void;
  draw(elapsed: number, fixedYaw?: number): void;
  portrait(pixels: number): string;
  dispose(): void;
}

interface StageOptions {
  brightness?: number;
  zoom?: number;
}

function framingDistance(
  size: THREE.Vector3,
  aspect: number,
  fillWidth: number,
  fillHeight: number,
): number {
  const reach = Math.tan(THREE.MathUtils.degToRad(FIELD_OF_VIEW / 2));
  const forHeight = size.y / fillHeight / (2 * reach);
  const forWidth = size.x / fillWidth / (2 * reach * aspect);
  return Math.max(forHeight, forWidth) + size.z / 2;
}

function createStage(
  key: string,
  look: Finish,
  model: HeadphoneModel,
  options: StageOptions = {},
): Stage {
  const brightness = options.brightness ?? 1;
  const zoom = options.zoom ?? 1;
  const isDarkBody = look === "black" || look === "midnight_blue";
  const canvas = document.createElement("canvas");
  const renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = (isDarkBody ? 1.05 : 0.8) * brightness;

  const scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  const studio = new RoomEnvironment();
  const environment = pmrem.fromScene(studio, 0.03);
  scene.environment = environment.texture;
  scene.environmentIntensity = isDarkBody ? 0.9 : 0.55;

  const keyLight = new THREE.DirectionalLight(0xffffff, isDarkBody ? 3.4 : 1.5);
  keyLight.position.set(-10, 16, 18);
  const rimLight = new THREE.DirectionalLight(isDarkBody ? 0xf3e5d8 : 0xebe6e0, isDarkBody ? 3.4 : 1.0);
  rimLight.position.set(14, 8, -16);
  scene.add(keyLight, rimLight);

  const camera = new THREE.PerspectiveCamera(FIELD_OF_VIEW, 1, 1, 400);

  const pivot = new THREE.Group();
  pivot.rotation.order = "ZXY";
  pivot.add(model.object);
  scene.add(pivot);

  pivot.rotation.set(REST_PITCH, REST_YAW, 0, "ZXY");
  pivot.updateMatrixWorld(true);
  const rest = new THREE.Box3().setFromObject(pivot, true);
  const restSize = rest.getSize(new THREE.Vector3());
  const restCentre = rest.getCenter(new THREE.Vector3());

  const frameCard = () => {
    const distance = framingDistance(
      restSize,
      camera.aspect,
      FILL_WIDTH * zoom,
      FILL_HEIGHT * zoom,
    );
    camera.position.set(restCentre.x, restCentre.y + distance * 0.035, distance);
    camera.lookAt(restCentre.x, restCentre.y, 0);
  };

  const reducedMotion = () =>
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const pose = (elapsed: number, fixedYaw?: number) => {
    pivot.rotation.z = 0;
    if (fixedYaw !== undefined) {
      pivot.rotation.set(REST_PITCH, fixedYaw, 0, "ZXY");
      pivot.position.y = 0;
      pivot.scale.setScalar(1);
      return;
    }
    const reduced = reducedMotion();
    const t = reduced ? 1 : clamp01(elapsed / SETTLE_MS);
    const turn = easeOutQuint(t);
    const idle = reduced ? 0 : Math.max(0, elapsed - SETTLE_MS) / 1000;
    pivot.rotation.y = REST_YAW - (1 - turn) * SPIN + 0.17 * Math.sin(idle * 0.75);
    pivot.rotation.x = REST_PITCH + (1 - turn) * 0.35 + 0.02 * Math.sin(idle * 0.9 + 1);
    pivot.position.y = -(1 - turn) * 3.2 + 0.1 * Math.sin(idle * 1.1);
    const grow = reduced ? 1 : clamp01(elapsed / (SETTLE_MS * 0.62));
    pivot.scale.setScalar(0.62 + 0.38 * easeOutBack(grow));
  };

  const fit = (width: number, height: number) => {
    if (width <= 0 || height <= 0) return;
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    frameCard();
    camera.updateProjectionMatrix();
  };

  const portrait = (pixels: number) => {
    const before = renderer.getSize(new THREE.Vector2());
    const ratio = renderer.getPixelRatio();
    renderer.setPixelRatio(1);
    renderer.setSize(pixels, pixels, false);
    pose(0, REST_YAW);
    camera.aspect = 1;
    const distance = framingDistance(restSize, 1, 0.94, 0.94);
    camera.position.set(restCentre.x, restCentre.y + distance * 0.035, distance);
    camera.lookAt(restCentre.x, restCentre.y, 0);
    camera.updateProjectionMatrix();
    const exposure = renderer.toneMappingExposure;
    renderer.toneMappingExposure = exposure * 1.2;
    renderer.render(scene, camera);
    const picture = canvas.toDataURL("image/png");
    renderer.toneMappingExposure = exposure;
    renderer.setPixelRatio(ratio);
    fit(before.x, before.y);
    return picture;
  };

  fit(CANVAS_WIDTH, CANVAS_HEIGHT);
  pose(0);
  renderer.compile(scene, camera);
  renderer.render(scene, camera);

  return {
    key,
    canvas,
    fit,
    draw(elapsed, fixedYaw) {
      pose(elapsed, fixedYaw);
      renderer.render(scene, camera);
    },
    portrait,
    dispose() {
      model.dispose();
      environment.dispose();
      studio.dispose();
      pmrem.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
}

let stage: Stage | null = null;
let building: {
  finish: Finish;
  done: Promise<Stage | null>;
} | null = null;
let unavailable = false;

async function build(finish: Finish): Promise<Stage | null> {
  if (stage?.key === finish) return stage;

  try {
    const next = createStage(finish, finish, buildHeadphones(finish));
    void backend.note(`3D headphones: built-in, ${finish}`);
    stage?.dispose();
    stage = next;
  } catch (err) {
    console.error("WebGL 3D unavailable; falling back to 2D illustration", err);
    stage = null;
    unavailable = true;
  }
  return stage;
}

export function prepareHeadphones3D(finish: Finish): Promise<Stage | null> {
  if (unavailable) return Promise.resolve(null);
  if (building?.finish !== finish) {
    const before = building?.done ?? Promise.resolve(null);
    building = {
      finish,
      done: before.then(() => build(finish)),
    };
  }
  return building.done;
}

const portraits = new Map<string, string>();

export async function headphonePortrait(
  finish: Finish,
  pixels: number,
): Promise<string | null> {
  await prepareHeadphones3D(finish);
  if (!stage) return null;
  const cacheKey = `${stage.key}@${pixels}`;
  let picture = portraits.get(cacheKey);
  if (!picture) {
    picture = stage.portrait(pixels);
    portraits.set(cacheKey, picture);
  }
  return picture;
}

export interface Headphones3DProps {
  finish: Finish;
  play: boolean;
  className?: string;
  onUnavailable: () => void;
  fixedYaw?: number;
}

export function Headphones3D({
  finish,
  play,
  className,
  onUnavailable,
  fixedYaw,
}: Headphones3DProps) {
  const host = useRef<HTMLDivElement>(null);
  const [shown, setShown] = useState<Stage | null>(null);
  const report = useRef(onUnavailable);
  report.current = onUnavailable;

  useLayoutEffect(() => {
    let attached: Stage | null = null;
    let cancelled = false;

    void prepareHeadphones3D(finish).then(() => {
      if (cancelled || !host.current) return;
      if (!stage) {
        report.current();
        return;
      }
      attached = stage;
      host.current.appendChild(stage.canvas);
      stage.fit(host.current.clientWidth || CANVAS_WIDTH, host.current.clientHeight || CANVAS_HEIGHT);
      const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      stage.draw(reduced ? SETTLE_MS : 0, fixedYaw ?? (reduced ? REST_YAW : undefined));
      setShown(stage);
    });

    return () => {
      cancelled = true;
      attached?.canvas.remove();
      setShown(null);
    };
  }, [finish, fixedYaw]);

  useEffect(() => {
    if (!play || !shown) return;
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      shown.draw(SETTLE_MS, fixedYaw ?? REST_YAW);
      return;
    }
    const startedAt = performance.now();
    let frame = requestAnimationFrame(function tick(now) {
      shown.draw(now - startedAt, fixedYaw);
      frame = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(frame);
  }, [play, shown, fixedYaw]);

  return <div ref={host} className={className} aria-hidden="true" />;
}
