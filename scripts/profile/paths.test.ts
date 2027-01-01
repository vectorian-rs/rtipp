import { expect, test } from "bun:test";
import { aggregate } from "./paths";

const counts = {
  requested: 3,
  successful: 2,
  verified: 2,
  uniquePaths: 1,
  uniqueDirectories: 1,
  totalBytes: 16,
  uniqueBytes: 8,
  radixBytes: 8,
  p50Bytes: 8,
  p95Bytes: 8,
  maxBytes: 8,
};

test("only numeric path aggregates cross the diagnostic boundary", () => {
  expect(aggregate(JSON.stringify(counts))).toEqual(counts);
  for (const change of [
    { path: "/invented" },
    { maxBytes: "/invented" },
    { requested: 1 },
    { verified: 3 },
    { radixBytes: 9 },
    { uniqueBytes: -1 },
    { p95Bytes: null },
  ]) {
    expect(() => aggregate(JSON.stringify({ ...counts, ...change }))).toThrow();
  }
  expect(() => aggregate("/invented")).toThrow("Invalid path summary");
});

test("no verified paths means no length distribution", () => {
  const empty = {
    requested: 2,
    successful: 1,
    verified: 0,
    uniquePaths: 0,
    uniqueDirectories: 0,
    totalBytes: 0,
    uniqueBytes: 0,
    radixBytes: 0,
    p50Bytes: null,
    p95Bytes: null,
    maxBytes: null,
  };
  expect(aggregate(JSON.stringify(empty))).toEqual(empty);
  expect(() => aggregate(JSON.stringify({ ...empty, maxBytes: 0 }))).toThrow();
});
