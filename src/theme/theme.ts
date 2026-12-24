export type ThemeMode = "light" | "dark" | "system";

export function applyTheme(mode: ThemeMode, accent?: string) {
  const effective =
    mode === "system"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light"
      : mode;
  document.documentElement.dataset.theme = effective;
  if (accent) {
    document.documentElement.style.setProperty("--md-primary", accent);
  }
}

export function watchSystemTheme(cb: () => void) {
  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  mq.addEventListener("change", cb);
  return () => mq.removeEventListener("change", cb);
}