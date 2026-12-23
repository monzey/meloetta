import assert from 'node:assert/strict';
import test from 'node:test';
import { absoluteTime, countdown, duration, exactDuration, exactTokens, plural, relativeTime, shortDuration, tokens } from './format.js';

test('formats durations at each unit boundary and retains exact seconds', () => {
  for (const [seconds, expected] of [
    [-2, '0s'], [42.5, '42s'], [59, '59s'], [60, '1m 00s'], [185, '3m 05s'],
    [3599, '59m 59s'], [3600, '1h 00m'], [3842, '1h 04m'],
    [86399, '23h 59m'], [86400, '1j 0h'], [93600, '1j 2h'],
  ]) {
    assert.equal(duration(seconds), expected);
  }
  assert.equal(exactDuration(3842.5), '3\u202f842,5 s');
  assert.equal(exactDuration(-2), '0 s');
  for (const [seconds, expected] of [
    [0, '0s'], [65, '1m 5s'], [60, '1m'], [185, '3m 5s'], [3600, '1h'], [3842, '1h 4m'], [86400, '1j'],
  ]) {
    assert.equal(shortDuration(seconds), expected);
  }
});

test('formats French token counts with fixed scale thresholds and full titles', () => {
  for (const [count, expected] of [
    [null, '—'], [0, '0'], [840, '840'], [999, '999'], [1000, '1 k'],
    [12400, '12,4 k'], [999999, '999,9 k'], [1000000, '1 M'], [1248930, '1,25 M'],
  ]) {
    assert.equal(tokens(count), expected);
  }
  assert.equal(exactTokens(1248930), '1\u202f248\u202f930');
  assert.equal(exactTokens(null), undefined);
  assert.equal(exactTokens(0), '0');
});

test('formats recent events relative to the local calendar and current clock', () => {
  const now = new Date(2026, 11, 11, 11, 30).getTime();
  for (const [beforeMs, expected] of [
    [-1000, undefined], [0, 'à l’instant'], [8000, 'il y a 8 s'], [59999, 'il y a 59 s'], [60000, 'il y a 1 min'],
    [180000, 'il y a 3 min'], [3599999, 'il y a 59 min'], [3600000, 'il y a 1 h'],
    [7200000, 'il y a 2 h'],
  ]) {
    assert.equal(relativeTime(now - beforeMs, now), expected);
  }
  assert.equal(relativeTime(new Date(2026, 11, 10, 23).getTime(), now), 'hier');
  assert.equal(relativeTime(new Date(2026, 11, 9, 23).getTime(), now), undefined);
  const afterMidnight = new Date(2026, 11, 11, 0, 3).getTime();
  assert.equal(relativeTime(afterMidnight - 6 * 60000, afterMidnight), 'il y a 6 min');
});

test('formats absolute timestamps with date, hours, minutes and seconds', () => {
  const at = new Date(2026, 11, 11, 11, 30, 12).getTime();
  assert.equal(absoluteTime(at), '11 déc. 2026, 11:30:12');
});

test('formats a retry countdown as T-MM:SS and clamps negatives', () => {
  assert.equal(countdown(59), 'T-00:59');
  assert.equal(countdown(119.5), 'T-02:00');
  assert.equal(countdown(0), 'T-00:00');
  assert.equal(countdown(-4), 'T-00:00');
  assert.equal(countdown(3600), 'T-60:00');
});

test('uses French singular for zero and one and plural for several', () => {
  assert.equal(plural(0, 'tour'), '0 tour');
  assert.equal(plural(1, 'tour'), '1 tour');
  assert.equal(plural(2, 'tour'), '2 tours');
  assert.equal(plural(2, 'journal', 'journaux'), '2 journaux');
});
