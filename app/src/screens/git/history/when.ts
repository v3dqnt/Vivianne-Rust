// Days in words.
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

/** `2026-01-31` as `31 Jan`, with the year when it is not this one. */
export function dayWords(day: string, now = new Date()): string {
  const [year, month, date] = day.split('-').map(Number)
  if (!year || !month || !date) return day
  const short = `${date} ${MONTHS[month - 1] ?? ''}`
  return year === now.getFullYear() ? short : `${short} ${year}`
}

/** Seconds since 1970 as `31 Jan 2026, 14:05`, where the person is. */
export function momentWords(at: number): string {
  const when = new Date(at * 1000)
  const two = (n: number) => String(n).padStart(2, '0')
  return `${when.getDate()} ${MONTHS[when.getMonth()]} ${when.getFullYear()}, ${two(when.getHours())}:${two(when.getMinutes())}`
}
