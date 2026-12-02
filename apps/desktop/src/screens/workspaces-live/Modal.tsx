// Small modal shell on the shared dialog styles (.dlg-scrim/.dlg). Escape and the scrim close it; focus is kept
// inside and returned to the opener on close.
import { useEffect, useRef, type ReactNode } from "react";

const FOCUSABLE = "button:not([disabled]), select:not([disabled]), input:not([disabled]), textarea, [tabindex='0']";

export function Modal({ title, onClose, wide, children, id = "wm" }: { title: string; onClose: () => void; wide?: boolean; children: ReactNode; id?: string }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const back = document.activeElement as HTMLElement | null;
    const first = box.current?.querySelector<HTMLElement>(FOCUSABLE); first?.focus();
    return () => { if (back && document.contains(back)) back.focus(); };
  }, []);
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); return; }
    if (e.key !== "Tab" || !box.current) return;
    const f = [...box.current.querySelectorAll<HTMLElement>(FOCUSABLE)]; if (!f.length) return;
    const i = f.indexOf(document.activeElement as HTMLElement);
    if (e.shiftKey && i <= 0) { e.preventDefault(); f[f.length - 1].focus(); } else if (!e.shiftKey && i === f.length - 1) { e.preventDefault(); f[0].focus(); }
  };
  return <div className="dlg-scrim" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }} onKeyDown={onKey}>
    <div ref={box} className={`dlg wdlg${wide ? " dlg--wide" : ""}`} role="dialog" aria-modal="true" aria-labelledby={`${id}-t`}>
      <h2 id={`${id}-t`}>{title}</h2>
      {children}
    </div>
  </div>;
}
