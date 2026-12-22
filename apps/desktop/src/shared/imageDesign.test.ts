import { describe, expect, it } from "vitest";
import { firstImage, imageProblem, imageTitle, IMAGE_LIMIT } from "./imageDesign";

describe("images a design starts from", () => {
  it("takes the image types an agent can read and nothing else", () => {
    expect(imageProblem({ name: "Checkout.png", type: "image/png", size: 10 })).toBeNull();
    expect(imageProblem({ name: "sketch.JPG", type: "", size: 10 })).toBeNull();
    expect(imageProblem({ name: "export.webp", type: "image/webp", size: 10 })).toBeNull();
    expect(imageProblem({ name: "spec.pdf", type: "application/pdf", size: 10 })).toBe("notImage");
    expect(imageProblem({ name: "logo.svg", type: "image/svg+xml", size: 10 })).toBe("notImage");
    expect(imageProblem({ name: "png", type: "", size: 10 })).toBe("notImage");
  });

  it("refuses an empty file and one over the limit", () => {
    expect(imageProblem({ name: "a.png", type: "image/png", size: 0 })).toBe("empty");
    expect(imageProblem({ name: "a.png", type: "image/png", size: IMAGE_LIMIT + 1 })).toBe("tooLarge");
    expect(imageProblem({ name: "a.png", type: "image/png", size: IMAGE_LIMIT })).toBeNull();
  });

  it("picks the first image of a drop that carries other files", () => {
    const text = new File(["x"], "notes.txt", { type: "text/plain" });
    const shot = new File(["x"], "shot.png", { type: "image/png" });
    expect(firstImage([text, shot])).toBe(shot);
    expect(firstImage([text])).toBeNull();
  });

  it("names the design after the file, and a paste after nothing", () => {
    expect(imageTitle("/Users/me/Desktop/Checkout sketch.jpg", "Screenshot")).toBe("Checkout sketch");
    expect(imageTitle("image.png", "Screenshot")).toBe("Screenshot");
    expect(imageTitle("/r/.threadline/attachments/SHOP-1/paste-1700.png", "Screenshot")).toBe("Screenshot");
    expect(imageTitle("", "Screenshot")).toBe("Screenshot");
  });
});
