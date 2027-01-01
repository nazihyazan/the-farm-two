import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from 'react';
import type { GameState, ItemId } from '../types';
import {
  DEFAULT_MAP_VIEW,
  drawScene,
  mapViewTileFromPoint,
  type DrawDrone,
  type MapView,
} from '../game/draw';
import { type ActiveTile, type ReplayEngine } from '../game/replay';
import type { Season } from '../game/seasons';

interface Props {
  engineRef: RefObject<ReplayEngine | null>;
  committedRef: RefObject<GameState | null>;
  /** Short speech-bubble line drawn above the lead drone (error quips). */
  bubble?: string | null;
  /** Cosmetic season palette; defaults to summer. */
  season?: Season;
  /** Clockwise quarter turns applied to the whole map (0..3). */
  rotation?: number;
  /** Orbiting 3D camera (base orientation before the quarter-turn offset). */
  view?: MapView;
  /** Fired once after a drag-orbit gesture so the panel can persist it. */
  onViewCommit?: (view: MapView) => void;
}

/** Maps a client pointer position into the canvas's untransformed pixel space
 * so the CSS-tilted diorama can still map hover to the right tile. */
function clientToCanvas(
  canvas: HTMLCanvasElement,
  clientX: number,
  clientY: number,
  side: number,
): { mx: number; my: number } {
  const cs = getComputedStyle(canvas);
  const tr = cs.transform;
  if (!tr || tr === 'none') {
    const rect = canvas.getBoundingClientRect();
    return { mx: clientX - rect.left, my: clientY - rect.top };
  }
  const nums = tr.match(/-?[0-9.]+(?:e[-+]?[0-9]+)?/gi)?.map(Number) ?? [];
  if (nums.length !== 16 && nums.length !== 6) {
    const rect = canvas.getBoundingClientRect();
    return { mx: clientX - rect.left, my: clientY - rect.top };
  }
  const parent = canvas.parentElement as HTMLElement | null;
  const pr = parent ? parent.getBoundingClientRect() : canvas.getBoundingClientRect();
  const layoutLeft = pr.left + canvas.offsetLeft - (parent ? parent.clientLeft : 0);
  const layoutTop = pr.top + canvas.offsetTop - (parent ? parent.clientTop : 0);
  const originParts = (cs.transformOrigin || '').split(' ').map((v) => parseFloat(v) || 0);
  const ox = originParts[0] || side / 2;
  const oy = originParts[1] || side / 2;
  const relX = clientX - (layoutLeft + ox);
  const relY = clientY - (layoutTop + oy);
  const mat = nums.length === 16 ? new DOMMatrix(nums) : new DOMMatrix(nums);
  const inv = mat.inverse();
  // CSS matrix3d stores values column-major; apply full 4x4 inverse with w divide.
  const X = inv.m11 * relX + inv.m21 * relY + inv.m41;
  const Y = inv.m12 * relX + inv.m22 * relY + inv.m42;
  const W = inv.m14 * relX + inv.m24 * relY + inv.m44 || 1;
  return { mx: X / W + ox, my: Y / W + oy };
}

export function FarmCanvas({
  engineRef,
  committedRef,
  bubble = null,
  season = 'summer',
  rotation = 0,
  view,
  onViewCommit,
}: Props) {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const hoverRef = useRef<{ x: number; y: number } | null>(null);
  const viewRef = useRef<MapView>(view ?? DEFAULT_MAP_VIEW);
  const rotationRef = useRef(rotation);
  rotationRef.current = rotation;
  const dragRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    startView: MapView;
    moved: boolean;
  } | null>(null);
  const [side, setSide] = useState(480);
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    if (view) viewRef.current = view;
  }, [view]);

  const effectiveView = (base: MapView): MapView => ({
    yaw: base.yaw + (rotationRef.current * Math.PI) / 2,
    tilt: base.tilt,
    zoom: base.zoom,
  });

  // Fit a square canvas inside the flexible stage.
  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const update = () => {
      const rect = el.getBoundingClientRect();
      const next = Math.floor(Math.max(160, Math.min(rect.width, rect.height)));
      setSide((prev) => (Math.abs(prev - next) > 1 ? next : prev));
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Continuous render loop. Simulation state is read straight from refs so
  // React never has to reconcile 1024 tiles at 60fps.
  useEffect(() => {
    let raf = 0;
    const render = (now: number) => {
      const canvas = canvasRef.current;
      const committed = committedRef.current;
      const engine = engineRef.current;
      const active = !!(engine && engine.active);
      const state = active ? engine!.state : committed;
      if (canvas && state) {
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const px = Math.round(side * dpr);
        if (canvas.width !== px || canvas.height !== px) {
          canvas.width = px;
          canvas.height = px;
        }
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          let hoverTile = hoverRef.current;
          if (hoverTile && (hoverTile.x >= state.size || hoverTile.y >= state.size)) {
            hoverRef.current = null;
            hoverTile = null;
          }
          let drones: DrawDrone[];
          let activeTiles: ActiveTile[] = [];
          if (active && engine) {
            const frame = engine.sampleFrame();
            drones = frame.drones;
            activeTiles = frame.activeTiles;
          } else if (engine && engine.done) {
            drones = engine.restingDrones();
          } else {
            drones = [{ id: 0, x: 0, y: 0 }];
          }
          drawScene({
            ctx,
            width: side,
            height: side,
            now,
            state,
            patchTime: active && engine ? engine.patchTime : null,
            simTime: active && engine ? engine.simTime : state.time,
            drones,
            activeTiles,
            popups: active && engine ? engine.popups : [],
            animatePopups: active,
            hover: hoverTile,
            season,
            bubble,
            rotation,
            view: effectiveView(viewRef.current),
          });
        }
      }
      raf = requestAnimationFrame(render);
    };
    raf = requestAnimationFrame(render);
    return () => cancelAnimationFrame(raf);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [side, engineRef, committedRef, bubble, season, rotation]);

  const updateHoverFromPointer = (clientX: number, clientY: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const engine = engineRef.current;
    const active = !!(engine && engine.active);
    const state = active ? engine!.state : committedRef.current;
    if (!state) return;
    const { mx, my } = clientToCanvas(canvas, clientX, clientY, side);
    const tile = mapViewTileFromPoint(mx, my, side, side, state.size, effectiveView(viewRef.current));
    hoverRef.current = tile;
  };

  const handlePointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    dragRef.current = {
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      startView: { ...viewRef.current },
      moved: false,
    };
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // Pointer capture is best-effort (older browsers/touch).
    }
    updateHoverFromPointer(e.clientX, e.clientY);
  };

  const handlePointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const drag = dragRef.current;
    if (drag) {
      const dx = e.clientX - drag.startX;
      const dy = e.clientY - drag.startY;
      if (!drag.moved && Math.hypot(dx, dy) > 4) {
        drag.moved = true;
        setDragging(true);
        hoverRef.current = null;
      }
      if (drag.moved) {
        viewRef.current = {
          yaw: drag.startView.yaw - dx * 0.0072,
          tilt: Math.max(0.08, Math.min(1.14, drag.startView.tilt - dy * 0.0052)),
          zoom: drag.startView.zoom,
        };
        return;
      }
    }
    updateHoverFromPointer(e.clientX, e.clientY);
  };

  const finishDrag = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const drag = dragRef.current;
    if (!drag) return;
    dragRef.current = null;
    try {
      canvasRef.current?.releasePointerCapture(drag.pointerId);
    } catch {
      // Ignore if capture was never taken.
    }
    if (drag.moved) {
      setDragging(false);
      onViewCommit?.({ ...viewRef.current });
    } else {
      updateHoverFromPointer(e.clientX, e.clientY);
    }
  };

  const handlePointerLeave = () => {
    if (dragRef.current) return;
    hoverRef.current = null;
  };

  const turnDegrees = (((Math.round(rotation) % 4) + 4) % 4) * 90;

  return (
    <div ref={stageRef} className="farm-stage">
      <div className="canvas-shell" style={{ width: side, height: side }}>
        <canvas
          ref={canvasRef}
          className={`farm-canvas ${dragging ? 'is-orbiting' : ''}`}
          style={{ width: side, height: side, touchAction: 'none' }}
          onPointerMove={handlePointerMove}
          onPointerLeave={handlePointerLeave}
          onPointerDown={handlePointerDown}
          onPointerUp={finishDrag}
          onPointerCancel={finishDrag}
          aria-label="Rotatable 3D view of the farm field"
          role="img"
          data-season={season}
          data-rotation={turnDegrees}
          data-quip={bubble ?? ''}
        />

      </div>
    </div>
  );
}

export type { ItemId };
