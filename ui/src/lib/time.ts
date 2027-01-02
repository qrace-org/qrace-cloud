import {
  DateTime,
  Duration,
  DurationLike,
  DurationLikeObject,
  DurationUnit,
} from "luxon";

/** The units of time that people read, with how many seconds each has. */
const UNITS: [name: string, seconds: number, plural?: string][] = [
  ["year", 31_536_000, "years"],
  ["month", 2_592_000, "months"],
  ["day", 86_400, "days"],
  ["h", 3600],
  ["min", 60],
];

/** Writes a number of days, which is without limit if there is none. */
export function formatDays(days?: number | null): string {
  if (days == null) return "Without limit";
  return days === 1 ? "1 day" : `${days} days`;
}

/** @returns undefined where the string holds no integer */
export function parseOptionalInt(value: string): number | undefined {
  const result = parseInt(value);
  return isNaN(result) ? undefined : result;
}

/** Parses an ISO time string (HH:mm[:ss][.SSSSSS]) */
export function extractTime(value: string): Time {
  const timeRegex = /(\d\d):(\d\d)(:(\d\d))?(\.(\d+))?/;
  const [
    _wholeValue,
    hourStr,
    minuteStr,
    _colonAndSeconds,
    secondStr,
    _pointAndMillisecons,
    millisecondStr,
  ] = timeRegex.exec(value) ?? [];
  return {
    hour: parseOptionalInt(hourStr),
    minute: parseOptionalInt(minuteStr),
    second: parseOptionalInt(secondStr),
    millisecond: parseOptionalInt(millisecondStr),
  };
}

/** Formats a Time as an ISO time string (HH:mm[:ss][.SSSSSS]) */
export function formatTime({
  hour,
  minute,
  second,
  millisecond,
}: Time): string {
  const paddedMinute = `${minute}`.padStart(2, "0");
  const paddedSecond = `${second}`.padStart(2, "0");
  const paddedHour = `${hour}`.padStart(2, "0");
  const secondStr = second === undefined ? "" : `:${paddedSecond}`;
  const secondsAndMilliseconds =
    millisecond === undefined
      ? secondStr
      : `${secondStr || "00"}.${millisecond}`; // if milliseconds exist without seconds, have 00 as seconds

  return `${paddedHour}:${paddedMinute}${secondsAndMilliseconds}`;
}

/** Writes how far away a time is, as "just now", "5 min ago" or "in 3 days". */
export function formatRelative(date: DateTime): string {
  const seconds = date.diffNow().as("seconds");
  const distance = Math.abs(seconds);
  const unit = UNITS.find(([, length]) => distance >= length);
  if (!unit) return seconds > 0 ? "now" : "just now";

  const [name, length, plural = name] = unit;
  const count = Math.floor(distance / length);
  const text = `${count} ${count === 1 ? name : plural}`;
  return seconds < 0 ? `${text} ago` : `in ${text}`;
}

/** Writes the day of a time in ISO 8601, as "Jan 29, 2027". */
export function formatDay(time: string): string {
  return DateTime.fromISO(time).toLocaleString(DateTime.DATE_MED);
}

/** Writes a time in ISO 8601 where the reader is, as "Jan 29, 2027, 9:00 AM". */
export function formatDateTime(time: string): string {
  return DateTime.fromISO(time).toLocaleString(DateTime.DATETIME_MED);
}

/** Writes a time where the reader is as a field for a date and a time takes it, as "2027-01-29T09:00". */
export function formatInputTime(time: DateTime): string {
  return time.toFormat("yyyy-MM-dd'T'HH:mm");
}

/** Writes a length of time in the largest unit of which there is at least one, as "1.5 h". */
export function formatSeconds(seconds: number): string {
  if (seconds <= 0) return "0 h";
  if (seconds >= 3600) return `${roundToTenth(seconds / 3600)} h`;
  if (seconds >= 60) return `${roundToTenth(seconds / 60)} min`;
  return `${roundToTenth(seconds)} s`;
}

/** Combines a date and a time into one DateTime */
export function mergeDatetime(value: {
  date?: Date;
  time?: Time | DateTime;
}): DateTime {
  const { date = new Date(), time = {} } = value;
  const { hour, minute, second, millisecond } = time;
  return DateTime.fromJSDate(date).set({ hour, minute, second, millisecond });
}

/**
 * Splits a duration over the units from maxUnit down to minUnit, each a whole number,
 * which luxon's Duration does not do
 */
export function convertToInputDuration(
  value: DurationLike,
  options: {
    maxUnit?: keyof InputDuration;
    minUnit?: keyof InputDuration;
  } = {},
): InputDuration & Duration {
  const durationValue = Duration.fromDurationLike(value);
  const { maxUnit = "days", minUnit = "milliseconds" } = options;

  const units: DurationUnit[] = [
    "days",
    "hours",
    "minutes",
    "seconds",
    "milliseconds",
  ];
  const startIndex = units.indexOf(maxUnit);
  const endIndex = units.indexOf(minUnit) + 1;

  const durationLikeObj: DurationLikeObject = {};
  for (const unit of units.slice(startIndex, endIndex)) {
    durationLikeObj[unit] = Math.trunc(
      durationValue.minus(durationLikeObj).as(unit),
    );
  }

  return Duration.fromObject(durationLikeObj);
}

export type Time = {
  hour?: number;
  minute?: number;
  second?: number;
  millisecond?: number;
};

export type InputDuration = {
  days?: number;
  hours?: number;
  minutes?: number;
  seconds?: number;
  milliseconds?: number;
};

function roundToTenth(value: number): number {
  return Math.round(value * 10) / 10;
}
