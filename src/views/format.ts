export function size(bytes: number) {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes,
    i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return (
    value.toLocaleString(undefined, {
      maximumFractionDigits: value < 10 ? 2 : 1,
    }) +
    " " +
    units[i]
  );
}
export function eta(seconds: number) {
  const s = Math.max(1, Math.ceil(seconds));
  if (s < 60) return s + "s";
  if (s < 3600) return Math.floor(s / 60) + "m " + (s % 60) + "s";
  return Math.floor(s / 3600) + "h " + Math.floor((s % 3600) / 60) + "m";
}
