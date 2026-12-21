import { describe, expect, it } from "vitest";
import { codecOf, UnitReader } from "./deviceVideo";

const framed = (key: boolean, bytes: number[]) => [0, 0, 0, bytes.length, key ? 1 : 0, ...bytes];

describe("device video", () => {
  it("reads units split anywhere across chunks", () => {
    const wire = Uint8Array.from([...framed(true, [0, 0, 0, 1, 0x67, 0x64, 0x00, 0x33, 9]), ...framed(false, [0, 0, 0, 1, 0x41, 7])]);
    const r = new UnitReader();
    const got = [...r.push(wire.slice(0, 3)), ...r.push(wire.slice(3, 12)), ...r.push(wire.slice(12))];
    expect(got.map((u) => u.key)).toEqual([true, false]);
    expect(Array.from(got[1]?.data ?? [])).toEqual([0, 0, 0, 1, 0x41, 7]);
    expect(r.push(new Uint8Array())).toEqual([]);
  });

  it("names the codec from the key frame's SPS", () => {
    expect(codecOf(Uint8Array.from([0, 0, 0, 1, 0x67, 0x64, 0x00, 0x33, 0xac, 0x13]))).toBe("avc1.640033");
    expect(codecOf(Uint8Array.from([0, 0, 1, 0x27, 0x42, 0xe0, 0x1f, 0, 0]))).toBe("avc1.42e01f");
    expect(codecOf(Uint8Array.from([0, 0, 0, 1, 0x41, 1, 2, 3, 4]))).toBeNull();
  });
});
