import type { Routine } from './types';

const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const DAY = 24 * 60 * 60 * 1000;

const list = (items: string[]) =>
  items.length > 1 ? `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}` : items.join('');

const pad = (n: number) => String(n).padStart(2, '0');

/** A local day from YYYY-MM-DD. */
const day = (text: string) => {
  const [year, month, date] = text.split('-').map(Number);
  return new Date(year, month - 1, date);
};

const fullDate = (date: Date, now: Date) =>
  date.toLocaleDateString('en-GB', {
    day: 'numeric', month: 'long', year: date.getFullYear() === now.getFullYear() ? undefined : 'numeric',
  });

function ordinal(n: number) {
  const end = n % 100 > 10 && n % 100 < 14 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] ?? 'th';
  return `${n}${end}`;
}

/** For example "Every weekday at 08:00". */
export function repeats({ schedule: s }: Routine['spec'], now = new Date()) {
  const at = list(s.times);
  const until = s.until && s.repeat !== 'once' ? `, until ${fullDate(day(s.until), now)}` : '';
  switch (s.repeat) {
    case 'once': return `Once on ${fullDate(day(s.start), now)} at ${at}`;
    case 'weekly': {
      const days = [...(s.weekdays ?? [])].sort((a, b) => a - b);
      const set = days.join('');
      const names = set === '1234567' ? 'day' : set === '12345' ? 'weekday'
        : list(days.map((d) => (days.length > 2 ? DAYS[d - 1].slice(0, 3) : DAYS[d - 1]))) || 'week';
      return `Every ${names} at ${at}${until}`;
    }
    case 'monthly': return `Every month on the ${ordinal(Number(s.start.slice(8)))} at ${at}${until}`;
    default: return `Every day at ${at}${until}`;
  }
}

function relative(date: Date, time: string, now: Date) {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const days = Math.round((new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime() - today) / DAY);
  const name = days === 0 ? 'Today' : days === 1 ? 'Tomorrow' : days === -1 ? 'Yesterday'
    : days > 1 && days < 7 ? DAYS[(date.getDay() + 6) % 7]
    : fullDate(date, now);
  return `${name} at ${time}`;
}

/** The server sends the next run as "2026-12-28 08:00 CET", in the time zone of the routine. */
export function nextRun(routine: Routine, now = new Date(), zone = Intl.DateTimeFormat().resolvedOptions().timeZone) {
  const [date, time, name] = routine.next?.split(' ') ?? [];
  if (!time) return null;
  return relative(day(date), time, now) + (routine.spec.schedule.timezone === zone ? '' : ` ${name}`);
}

export function ranAt(seconds: number, now = new Date()) {
  const date = new Date(seconds * 1000);
  return relative(date, `${pad(date.getHours())}:${pad(date.getMinutes())}`, now);
}

export type RoutineState = 'running' | 'queued' | 'paused' | 'active' | 'finished';

export function routineState(r: Routine): RoutineState {
  return r.status === 'running' ? 'running' : r.queued ? 'queued' : r.paused ? 'paused' : r.next ? 'active' : 'finished';
}
