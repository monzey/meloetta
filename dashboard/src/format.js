export const number = new Intl.NumberFormat('fr');

const exactNumber = new Intl.NumberFormat('fr', { maximumFractionDigits: 20 });
const thousands = new Intl.NumberFormat('fr', { maximumFractionDigits: 1 });
const millions = new Intl.NumberFormat('fr', { maximumFractionDigits: 2 });
const date = new Intl.DateTimeFormat('fr', { dateStyle: 'medium', timeStyle: 'medium' });
const padded = (value) => String(value).padStart(2, '0');

export function exactDuration(value) {
  return `${exactNumber.format(Math.max(0, value))} s`;
}

export function duration(value) {
  const total = Math.max(0, Math.floor(value));
  const minutes = Math.floor(total / 60);
  const hours = Math.floor(minutes / 60);
  const days = Math.floor(hours / 24);
  if (days) return `${number.format(days)}j ${hours % 24}h`;
  if (hours) return `${hours}h ${padded(minutes % 60)}m`;
  if (minutes) return `${minutes}m ${padded(total % 60)}s`;
  return `${total}s`;
}

export function shortDuration(value) {
  const total = Math.max(0, Math.floor(value));
  const seconds = total % 60;
  const minutes = Math.floor(total / 60);
  const hours = Math.floor(minutes / 60);
  const days = Math.floor(hours / 24);
  if (days) return hours % 24 ? `${number.format(days)}j ${hours % 24}h` : `${number.format(days)}j`;
  if (hours) return minutes % 60 ? `${hours}h ${minutes % 60}m` : `${hours}h`;
  if (minutes) return seconds ? `${minutes}m ${seconds}s` : `${minutes}m`;
  return `${total}s`;
}

export function exactTokens(value) {
  return value == null ? undefined : number.format(value);
}

export function tokens(value) {
  if (value >= 1_000_000) return `${millions.format(value / 1_000_000)} M`;
  if (value >= 1_000) return `${thousands.format(Math.min(value / 1_000, 999.9))} k`;
  return exactTokens(value) ?? '—';
}

export function absoluteTime(value) {
  return date.format(value);
}

export function relativeTime(value, now) {
  if (value > now) return undefined;
  const seconds = Math.floor((now - value) / 1000);
  if (seconds < 5) return 'à l’instant';
  if (seconds < 60) return `il y a ${seconds} s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `il y a ${minutes} min`;

  const midnight = new Date(now);
  midnight.setHours(0, 0, 0, 0);
  if (value >= midnight.getTime()) return `il y a ${Math.floor(minutes / 60)} h`;
  midnight.setDate(midnight.getDate() - 1);
  return value >= midnight.getTime() ? 'hier' : undefined;
}

export function plural(count, singular, multiple = `${singular}s`) {
  return `${number.format(count)} ${Math.abs(count) < 2 ? singular : multiple}`;
}

export function countdown(seconds) {
  const total = Math.max(0, Math.ceil(seconds));
  const minutes = Math.floor(total / 60);
  const rest = total % 60;
  return `T-${String(minutes).padStart(2, '0')}:${String(rest).padStart(2, '0')}`;
}
