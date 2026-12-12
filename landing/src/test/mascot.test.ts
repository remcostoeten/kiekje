import { describe, expect, it } from "vitest";

import { gazeToward } from "@/kiekje/mascot";

const BOX = { left: 100, top: 200, width: 96, height: 96 };

describe("gazeToward", () => {
  it("looks straight ahead when the pointer is on the centre", () => {
    expect(gazeToward(148, 248, BOX)).toEqual([0, 0]);
  });

  it("scales with distance inside three box widths", () => {
    const [x, y] = gazeToward(148 + 144, 248, BOX);
    expect(x).toBeCloseTo(0.5);
    expect(y).toBeCloseTo(0);
  });

  it("points up for a pointer above the box", () => {
    const [x, y] = gazeToward(148, 248 - 144, BOX);
    expect(x).toBeCloseTo(0);
    expect(y).toBeCloseTo(0.5);
  });

  it("stays a unit vector far away", () => {
    const [x, y] = gazeToward(148 - 3000, 248 + 4000, BOX);
    expect(Math.hypot(x, y)).toBeCloseTo(1);
    expect(x).toBeCloseTo(-0.6);
    expect(y).toBeCloseTo(-0.8);
  });
});
