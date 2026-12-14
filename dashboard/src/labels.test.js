import assert from 'node:assert/strict';
import test from 'node:test';
import { reason, reasons } from './labels.js';

test('labels max_failures_reached clearly in French', () => {
  assert.equal(reasons.max_failures_reached, 'Plafond d’échecs consécutifs atteint');
  assert.equal(reason('max_failures_reached'), 'Plafond d’échecs consécutifs atteint');
});

test('describes why another workflow delays a retry', () => {
  assert.equal(reason('workflow_routing_ambiguous'), 'Plusieurs workflows correspondent au ticket');
  assert.equal(reason('ticket_claimed_by_another_workflow'), 'Un autre workflow traite ce ticket');
});
