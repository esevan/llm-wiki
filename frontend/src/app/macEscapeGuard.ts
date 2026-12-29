/** Consume otherwise-unused Escape on macOS before WebKit runs its default
 * cancel operation. Modal and component handlers receive it first. */
export function installMacEscapeGuard(platform = navigator.platform) {
  if (!/^Mac/i.test(platform)) return () => {};
  const guard = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented || event.isComposing || event.keyCode === 229) return;
    // Native HTML dialogs must retain their default cancel behaviour. Custom
    // overlays handle Escape themselves at document capture or component level.
    if (document.querySelector("dialog[open]")) return;
    event.preventDefault();
  };
  window.addEventListener("keydown", guard);
  return () => window.removeEventListener("keydown", guard);
}
