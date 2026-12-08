/**
 * Zero-dependency browser helpers for RMA JS plugins and Process plugin UI pages.
 *
 * Designed to be copied straight into a plugin folder (or bundled into a single
 * script, since sandboxed RMA plugin frames cannot resolve bare ESM imports).
 */

export function getOpenRemote() {
  const api = typeof window !== 'undefined' ? window.openremote : undefined;
  if (!api || api.version !== 1) {
    throw new Error('window.openremote v1 bridge is not available in this frame.');
  }
  return api;
}

export function prefersReducedMotion() {
  if (typeof document !== 'undefined' && document.documentElement.hasAttribute('data-reduce-motion')) {
    return true;
  }
  return (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  if (attrs && typeof attrs === 'object') {
    for (const [key, value] of Object.entries(attrs)) {
      if (value === null || value === undefined || value === false) continue;
      if (key === 'className') node.className = String(value);
      else if (value === true) node.setAttribute(key, '');
      else node.setAttribute(key, String(value));
    }
  }
  for (const child of children) {
    if (child === null || child === undefined || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

export function bindComposerAction(inputId, handler, options = {}) {
  const api = getOpenRemote();
  return api.composer.onClick(async (detail) => {
    if (detail.input !== inputId) return;
    const composer = detail.composer;
    try {
      await api.composer.setState(
        inputId,
        {
          state: 'busy',
          label: options.busyLabel ?? 'Working',
          title: options.busyTitle ?? 'Working',
        },
        { composer },
      );
      await handler(detail, api);
    } catch (err) {
      await api.ui.toast(String(err?.message ?? err)).catch(() => {});
    } finally {
      await api.composer.setState(inputId, { state: 'idle' }, { composer }).catch(() => {});
    }
  });
}
