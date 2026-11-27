import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { SphereState } from "../api";

const DRAG_THRESHOLD = 4;

export default function Sphere() {
  const [state, setState] = useState<SphereState>("idle");
  const down = useRef<{ x: number; y: number } | null>(null);

  useEffect(() => {
    const un = listen<SphereState>("sphere-state", (e) => setState(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const onMove = async (e: React.PointerEvent) => {
    const d = down.current;
    if (!d || (e.buttons & 1) === 0) return;
    if (Math.hypot(e.screenX - d.x, e.screenY - d.y) > DRAG_THRESHOLD) {
      down.current = null; // начинаем drag ровно один раз, клик не сработает
      try {
        await getCurrentWindow().startDragging();
      } catch {
        /* кнопку уже отпустили — игнорируем */
      }
    }
  };

  return (
    <div
      className="stage"
      onPointerDown={(e) => {
        if (e.button === 0) down.current = { x: e.screenX, y: e.screenY };
      }}
      onPointerMove={onMove}
      onPointerUp={(e) => {
        if (e.button === 0 && down.current) {
          down.current = null;
          invoke("toggle_chat").catch(() => {});
        }
      }}
      onPointerLeave={() => (down.current = null)}
      onPointerCancel={() => (down.current = null)}
    >
      <div className="orb" data-state={state}>
        <div className="orb-sheen" />
        <div className="orb-glint" />
      </div>
    </div>
  );
}
