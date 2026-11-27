import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

export type SphereState = "idle" | "listening" | "thinking" | "speaking" | "error";

const DRAG_THRESHOLD = 4;

export default function Sphere() {
  const [state, setState] = useState<SphereState>("idle");
  const down = useRef<{ x: number; y: number } | null>(null);
  const dragging = useRef(false);

  useEffect(() => {
    const un = listen<SphereState>("sphere-state", (e) => setState(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const startDrag = async () => {
    if (dragging.current) return;
    dragging.current = true;
    try {
      await getCurrentWindow().startDragging();
    } catch (err) {
      console.warn("startDragging:", err);
    } finally {
      dragging.current = false;
      down.current = null;
      // Вернуть сферу в рабочую область и сохранить позицию.
      invoke("sphere_drag_finished").catch(() => {});
    }
  };

  const onMove = (e: React.PointerEvent) => {
    const d = down.current;
    if (!d || dragging.current) return;
    if (Math.hypot(e.screenX - d.x, e.screenY - d.y) > DRAG_THRESHOLD) {
      down.current = null;
      void startDrag();
    }
  };

  return (
    <div
      className="stage"
      onPointerDown={(e) => {
        if (e.button === 0 && !dragging.current) down.current = { x: e.screenX, y: e.screenY };
      }}
      onPointerMove={onMove}
      onPointerUp={() => {
        const was = down.current;
        down.current = null;
        if (was && !dragging.current) invoke("toggle_chat").catch(() => {});
      }}
      onPointerCancel={() => (down.current = null)}
    >
      <div className="orb" data-state={state}>
        <div className="orb-sheen" />
        <div className="orb-glint" />
      </div>
    </div>
  );
}
