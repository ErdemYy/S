// Page visibility that also covers native window states the WebView may not report as `document.hidden`
// (e.g. a minimised window). 3D rendering and the Focus ticker stop whenever `pageHidden()` is true.
let nativeHidden = false;

export const pageHidden = () => document.hidden || nativeHidden;

/** Called by the native shell on minimise / restore. Re-uses the standard event so existing listeners react. */
export function setNativeHidden(v: boolean) {
  if (v === nativeHidden) return;
  nativeHidden = v;
  document.dispatchEvent(new Event("visibilitychange"));
}
